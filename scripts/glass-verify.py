"""Capture checked Rune frames. Software Vulkan is explicit and kept separately."""
import argparse
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import zlib


def chunk(name, payload):
    return (struct.pack(">I", len(payload)) + name + payload
            + struct.pack(">I", zlib.crc32(name + payload)))


def png(data, width=1280, height=800):
    stride = width * 4
    if len(data) != height * stride:
        raise ValueError("Unexpected frame dimensions")
    rows = b"".join(b"\0" + data[i:i+stride] for i in range(0, len(data), stride))
    return (b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">2I5B", width, height, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows))
            + chunk(b"IEND", b""))


def export_frames(inputs, out):
    out.mkdir(parents=True, exist_ok=True)
    for scene in ("home", "create", "library", "settings", "cpu", "models", "palette", "dialog", "lab"):
        for theme in ("light", "dark"):
            for width, height in ((1440, 900), (860, 560), (1920, 1080)):
                stem = f"{scene}-{theme}" + ("" if width == 1440 else f"-{width}")
                raw = (inputs / f"{stem}.rgba").read_bytes()
                (out / f"{stem}.png").write_bytes(png(raw, width, height))
    for theme in ("light", "dark"):
        for scene in ("quality", "gpu", "model-list"):
            frame = inputs / f"{scene}-{theme}-860.rgba"
            (out / frame.with_suffix(".png").name).write_bytes(png(frame.read_bytes(), 860, 560))
        frame = inputs / f"contrast-{theme}.rgba"
        (out / frame.with_suffix(".png").name).write_bytes(png(frame.read_bytes(), 960, 550))


def encode_demo(inputs, out):
    out.mkdir(parents=True, exist_ok=True)
    movie = inputs / "demo.rgba"
    if movie.stat().st_size != 120 * 960 * 600 * 4:
        raise ValueError("Expected 120 application frames")
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba",
                    "-s", "960x600", "-framerate", "12", "-i", str(movie),
                    "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "15",
                    "-movflags", "+faststart", str(out / "workflow.mp4")], check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--software-vulkan", action="store_true",
                        help="Require a Vulkan CPU adapter. Never publish it as hardware.")
    parser.add_argument("--video", action="store_true",
                        help="Encode seven seconds of deterministic frames with ffmpeg.")
    parser.add_argument("--studio", choices=["after", "demo"],
                        help="Run only the V2 offline application matrix or motion timeline.")
    args = parser.parse_args()
    if args.studio and not args.software_vulkan:
        parser.error("the application studio requires --software-vulkan")
    if (args.video or args.studio == "demo") and not shutil.which("ffmpeg"):
        parser.error("--video requires ffmpeg with libx264")
    root = Path(__file__).resolve().parents[1]
    kind = "software-vulkan" if args.software_vulkan else "hardware"
    raw = root / "target" / "glass-evidence" / kind
    out = root / "screenshots" / "liquid-glass-v2" / kind
    tests = (["verify::glass_lab_software_vulkan"] if args.software_vulkan else
             ["renderer::live_lens_probe", "verify::glass_lab_acceptance"])
    env = os.environ.copy()
    env.pop("VEDIONOTES_GLASS_RECORD", None)
    if args.video:
        env["VEDIONOTES_GLASS_RECORD"] = "1"
    if args.studio:
        tests = ["verify::studio_motion" if args.studio == "demo" else "verify::studio_frames"]
    if args.studio == "after":
        tests.insert(0, "renderer::software_recovery")
        tests.insert(0, "verify::studio_pixels")
    for test in tests:
        result = subprocess.run(["cargo", "test", "-p", "vedionotes-desktop", "--locked",
                                 "--", "--ignored", "--exact", "glass::" + test, "--nocapture"],
                                cwd=root, env=env, stdout=subprocess.PIPE, text=True)
        print(result.stdout, end="", flush=True)
        if result.returncode or "test result: ok. 1 passed" not in result.stdout:
            raise SystemExit(f"Missing or unsuccessful acceptance test: {test}")
    if args.studio:
        inputs = root / "target" / "v2"
        if args.studio == "demo":
            encode_demo(inputs, out)
        else:
            export_frames(inputs / "after", out / "after")
        print(out)
        return
    for stage in (0, 4):
        timings = json.loads((raw / f"timing-{stage}.json").read_bytes())
        if len(timings) != (24 if args.software_vulkan else 120):
            raise ValueError("Incomplete timing history")
    out.mkdir(parents=True, exist_ok=True)
    for stage in (0, 4):
        shutil.copyfile(raw / f"timing-{stage}.json", out / f"timing-{stage}.json")
    for stem in ("A", "B", "C", "D", "E", "E-moved", "palette-light", "palette-dark",
                 "palette-light-off", "palette-dark-off"):
        (out / f"{stem}.png").write_bytes(png((raw / f"{stem}.rgba").read_bytes()))
    if args.video:
        movie = raw / "motion.rgba"
        if movie.stat().st_size != 7 * 24 * 1280 * 800 * 4:
            raise ValueError("Expected exactly seven seconds at 24 frames/s")
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba",
                        "-s", "1280x800", "-framerate", "24", "-i", str(movie),
                        "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "16",
                        "-movflags", "+faststart", str(out / "glass-lab.mp4")], check=True)
        movie.unlink()
    print(out)


if __name__ == "__main__":
    main()
