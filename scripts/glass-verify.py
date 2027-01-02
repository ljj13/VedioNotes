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
        (out / frame.with_suffix(".png").name).write_bytes(png(frame.read_bytes(), 960, 660))


def encode_demo(inputs, out):
    out.mkdir(parents=True, exist_ok=True)
    movie = inputs / "demo.rgba"
    if movie.stat().st_size != 120 * 960 * 600 * 4:
        raise ValueError("Expected 120 application frames")
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba",
                    "-s", "960x600", "-framerate", "12", "-i", str(movie),
                    "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "15",
                    "-movflags", "+faststart", str(out / "workflow.mp4")], check=True)


# Fixed, text-free samples in the 1440 x 900 fixtures. Each entry pairs a
# lens interior with nearby exposed backdrop (left, top, right, bottom).
# In the lab, x + 256 samples the same phase of the repeating moving image.
REGIONS = {
    "home": ((965, 176, 1120, 192), (965, 118, 1120, 134)),
    "create": ((345, 242, 461, 340), (345, 372, 461, 384)),
    "library": ((265, 598, 351, 825), (231, 598, 236, 825)),
    "settings": ((900, 164, 1100, 212), (900, 80, 1100, 112)),
    "cpu": ((935, 156, 1115, 189), (935, 84, 1115, 117)),
    "models": ((1110, 156, 1190, 178), (1110, 84, 1190, 106)),
    "palette": ((650, 102, 785, 130), (650, 45, 785, 60)),
    "dialog": ((800, 368, 890, 387), (970, 368, 1060, 387)),
    "lab": ((791, 405, 901, 472), (1047, 405, 1157, 472)),
}


def compare_frames(out):
    from PIL import Image, ImageChops

    def linear(v):
        s = v / 255
        return s / 12.92 if s <= 0.04045 else ((s + 0.055) / 1.055) ** 2.4

    lut = list(map(linear, range(256)))

    def luminance(rgb):
        r, g, b = rgb[:3]
        return 0.2126 * lut[r] + 0.7152 * lut[g] + 0.0722 * lut[b]

    def measure(image, rect):
        pixels = list(image.crop(rect).getdata())
        levels = list(map(luminance, pixels))
        color = "".join(f"{round(sum(channel) / len(pixels)):02X}" for channel in zip(*pixels))
        return {"box": rect, "rgb": "#" + color, "Y": sum(levels) / len(levels),
                "min_body_contrast": (min(levels) + 0.05) / (luminance((29, 29, 31)) + 0.05)}

    results = {}
    failures = []
    for scene, (lens, outside) in REGIONS.items():
        row = results[scene] = {}
        for stage in ("before", "after"):
            with Image.open(out / stage / f"{scene}-light.png") as image:
                if image.size != (1440, 900):
                    raise ValueError(f"Unexpected size for {stage} {scene}")
                rgb = image.convert("RGB")
                card = measure(rgb, lens)
                bg = measure(rgb, outside)
                row[stage] = {"card": card, "background": bg, "delta_Y": card["Y"] - bg["Y"]}
        with Image.open(out / "before" / f"{scene}-dark.png") as a, \
                Image.open(out / "after" / f"{scene}-dark.png") as b:
            if a.size != (1440, 900) or b.size != a.size:
                raise ValueError(f"Unexpected size for dark {scene}")
            diff = ImageChops.difference(a.convert("RGBA"), b.convert("RGBA"))
            row["dark_max_channel_delta"] = max(high for low, high in diff.getextrema())
            red, green, blue, alpha = diff.split()
            peak = ImageChops.lighter(ImageChops.lighter(red, green), ImageChops.lighter(blue, alpha))
            row["dark_pixels_changed"] = peak.width * peak.height - peak.histogram()[0]
        before, after = row["before"], row["after"]
        ratio = after["card"]["min_body_contrast"]
        print(f"{scene:10} delta Y {before['delta_Y']:+.4f} -> {after['delta_Y']:+.4f} "
              f"body {ratio:.2f}:1 dark changed={row['dark_pixels_changed']} "
              f"max={row['dark_max_channel_delta']}/255")
        # Allow one 8-bit quantization step. Report every changed pixel.
        if row["dark_max_channel_delta"] > 1 or after["delta_Y"] < 0 or ratio < 4.5:
            failures.append(scene)
    (out / "measurements.json").write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")
    if failures:
        raise SystemExit("Review failed for " + ", ".join(failures))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--software-vulkan", action="store_true",
                        help="Require a Vulkan CPU adapter. Never publish it as hardware.")
    parser.add_argument("--video", action="store_true",
                        help="Encode seven seconds of deterministic frames with ffmpeg.")
    parser.add_argument("--studio", choices=["after", "demo", "compare"],
                        help="Capture application frames, record motion, or compare V3 PNGs (Pillow).")
    args = parser.parse_args()
    if args.studio and not args.software_vulkan:
        parser.error("the application studio requires --software-vulkan")
    if (args.video or args.studio == "demo") and not shutil.which("ffmpeg"):
        parser.error("--video requires ffmpeg with libx264")
    root = Path(__file__).resolve().parents[1]
    kind = "software-vulkan" if args.software_vulkan else "hardware"
    raw = root / "target" / "glass-evidence" / kind
    out = root / "screenshots" / "liquid-glass-v3" / kind
    if args.studio == "compare":
        return compare_frames(out)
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
        inputs = root / "target" / "v3"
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
