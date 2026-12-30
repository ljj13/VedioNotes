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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--software-vulkan", action="store_true",
                        help="Require a Vulkan CPU adapter. Never publish it as hardware.")
    parser.add_argument("--video", action="store_true",
                        help="Encode seven seconds of deterministic frames with ffmpeg.")
    args = parser.parse_args()
    if args.video and not shutil.which("ffmpeg"):
        parser.error("--video requires ffmpeg with libx264")
    root = Path(__file__).resolve().parents[1]
    kind = "software-vulkan" if args.software_vulkan else "hardware"
    raw = root / "target" / "glass-evidence" / kind
    out = root / "screenshots" / "liquid-glass" / kind
    tests = (["verify::glass_lab_software_vulkan"] if args.software_vulkan else
             ["renderer::live_lens_probe", "verify::glass_lab_acceptance"])
    env = os.environ.copy()
    env.pop("VEDIONOTES_GLASS_RECORD", None)
    if args.video:
        env["VEDIONOTES_GLASS_RECORD"] = "1"
    for test in tests:
        result = subprocess.run(["cargo", "test", "-p", "vedionotes-desktop", "--locked",
                                 "--", "--ignored", "--exact", "glass::" + test, "--nocapture"],
                                cwd=root, env=env, stdout=subprocess.PIPE, text=True)
        print(result.stdout, end="", flush=True)
        if result.returncode or "test result: ok. 1 passed" not in result.stdout:
            raise SystemExit(f"Missing or unsuccessful acceptance test: {test}")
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
