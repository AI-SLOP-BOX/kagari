#!/usr/bin/env python3
"""Check Studio's 320x180, 24 fps, two-second export fixture.

Use a default toolbar text layer over the default dark background and a
two-second 440 Hz sine WAV. Export the same composition as PNG and H.264/AAC.
Pass the PNG and MP4 paths in that order. Requires ffmpeg and ffprobe.
"""
import argparse
import array
from fractions import Fraction
import json
import math
from pathlib import Path
import subprocess
import sys


def require(ok, message):
    if not ok:
        raise ValueError(message)


def decode(path, *options):
    return subprocess.check_output(
        ["ffmpeg", "-nostdin", "-v", "error", "-i", str(path), *options, "-"],
        timeout=30,
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("still", type=Path)
    parser.add_argument("movie", type=Path)
    args = parser.parse_args()
    streams = json.loads(subprocess.check_output([
        "ffprobe", "-v", "error", "-show_streams", "-of", "json", str(args.movie)
    ], timeout=10))["streams"]
    require(sorted(s["codec_name"] for s in streams) == ["aac", "h264"], "Expected H.264 and AAC")
    video = next(s for s in streams if s["codec_type"] == "video")
    require((video["width"], video["height"]) == (320, 180), "Unexpected video dimensions")
    require(Fraction(video["avg_frame_rate"]) == 24, "Expected 24 fps")
    with args.still.open("rb") as source:
        header = source.read(24)
    require(header[:8] == b"\x89PNG\r\n\x1a\n", "Expected PNG")
    require(int.from_bytes(header[16:20], "big") == 320 and
            int.from_bytes(header[20:24], "big") == 180, "Unexpected PNG dimensions")
    for stream in streams:
        require(abs(float(stream["duration"]) - 2) < 1 / 24, "Unexpected stream duration")

    gray = ("-pix_fmt", "gray", "-f", "rawvideo")
    png = decode(args.still, "-frames:v", "1", *gray)
    frames = decode(args.movie, "-frames:v", "49", *gray)
    size = 320 * 180
    require(len(png) == size and len(frames) == 48 * size, "Wrong image size or frame count")
    ink = [i for i, value in enumerate(png) if value > 128]
    require(len(ink) > 500, "Missing text")
    xs, ys = [i % 320 for i in ink], [i // 320 for i in ink]
    for axis, length in [(xs, 320), (ys, 180)]:
        require(min(axis) > 0 and max(axis) < length - 1, "Clipped text")
        require(abs(min(axis) + max(axis) + 1 - length) <= 2, "Off-center text")
    for n in range(48):
        frame = frames[n * size:(n + 1) * size]
        error = sum(abs(a - b) for a, b in zip(frame, png)) / size
        require(error < 4, f"Frame {n} differs from PNG (mean luma error {error:.2f})")
        require(sum(frame[i] > 100 for i in ink) > 0.95 * len(ink), f"Missing ink on frame {n}")

    samples = array.array("f", decode(args.movie, "-t", "3", "-ac", "1", "-ar", "48000", "-f", "f32le"))
    if sys.byteorder != "little":
        samples.byteswap()
    require(abs(len(samples) - 96000) <= 1024, "Audio length mismatch")
    rms = math.sqrt(sum(x * x for x in samples) / len(samples))
    require(0.01 < rms < 1, "Invalid audio level")
    hz = sum(a < 0 <= b for a, b in zip(samples, samples[1:])) * 48000 / len(samples)
    require(abs(hz - 440) < 3, f"Unexpected tone {hz:.2f} Hz")
    print(f"48 frames match PNG, centered text, audio {hz:.2f} Hz, RMS {rms:.3f}")


if __name__ == "__main__":
    main()
