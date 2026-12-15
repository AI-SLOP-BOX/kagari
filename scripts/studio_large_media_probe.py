"""Run the large Studio probes against the existing Linux build directory.

Example: python3 scripts/studio_large_media_probe.py ~/kagari-linux-check/target
The probes time CPU rendering and UI state synchronization, not presentation.
"""
import argparse
import os
from pathlib import Path
import subprocess
import sys
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", type=Path)
    args = parser.parse_args()
    target = args.target.resolve(strict=True)
    if sys.platform != "linux" or not (target / "debug/deps").is_dir():
        parser.error("Run on Linux and supply an existing Cargo target with debug/deps")
    root = Path(__file__).absolute().parents[1]
    with tempfile.TemporaryDirectory(prefix="kagari-media-probe-") as folder:
        env = dict(os.environ, CARGO_TARGET_DIR=str(target), TMPDIR=folder,
                   XDG_CONFIG_HOME=str(Path(folder) / "config"))
        command = ["cargo", "test", "-j", "4", "--bin", "kagari-studio", "--features", "ame,cli"]
        flags = ["--", "--ignored", "--nocapture"]
        subprocess.run(command + ["large_composition_probe"] + flags,
                       cwd=root, env=env, check=True)
        for width in (3840, 7680):
            path = Path(folder) / f"test-{width}.mp4"
            source = f"s={width}x{width * 9 // 16}:r=24:d=0.5"
            # Encode the frame index in five green-channel bits. Yellow
            # preserves red coverage and cyan preserves blue coverage.
            filters = ["[0:v][1:v]concat=n=2:v=1:a=0"]
            for bit in range(5):
                for color, first in (("yellow", 0), ("cyan", 12)):
                    filters.append(
                        f"drawbox=x={128 * bit}:y=0:w=128:h=128:c={color}:t=fill:"
                        f"enable='between(n,{first},{first + 11})*bitand(n,{1 << bit})'"
                    )
            subprocess.run([
                "ffmpeg", "-nostdin", "-v", "error",
                "-f", "lavfi", "-i", f"color=red:{source}",
                "-f", "lavfi", "-i", f"color=blue:{source}",
                "-filter_complex", ",".join(filters),
                "-threads", "3", "-c:v", "mpeg4", "-q:v", "3", "-g", "12", str(path)
            ], check=True, timeout=120)
            print(f"Testing {width}px video", flush=True)
            env["KAGARI_PROBE_VIDEO"] = str(path)
            env["KAGARI_MARKER_SIZE"] = str(128 * 960 // width)
            subprocess.run(command + ["large_video_import_seek_probe"] + flags,
                           cwd=root, env=env, check=True)


if __name__ == "__main__":
    main()
