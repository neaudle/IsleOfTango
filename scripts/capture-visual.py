#!/usr/bin/env python3
"""Capture the fixed reference scenes of the graphical previewer.

    python scripts/capture-visual.py [--exe target/debug/sim_preview.exe] [--out docs/visual] [scene ...]

Each scene is a deterministic seed, minute and camera taken from the previewer's
own --capture-* flags. Output is a half-size PNG per scene plus a verdict line:
a missing file, a panic in the log, or an almost uniform image (nothing drew) is
reported as FAIL and the script exits non-zero. Appearance is still judged by
looking at the images; this only catches missing assets and rendering failures.
"""
import subprocess, sys, os, pathlib
from PIL import Image, ImageStat

SCENES = {
    # name: (seed, minute, preview args, produced file)
    "island": (42, 5100, ["--capture-town", "10000", "-1500", "34000"], "town.png"),
    "village": (42, 5100, ["--capture-town", "600", "400", "1800"], "town.png"),
    "street": (42, 5100, ["--capture-town", "560", "330", "140"], "town.png"),
    "harbor": (42, 5100, ["--capture-harbor"], "harbor.png"),
    "house": (42, 5100, ["--capture-building", "home", "3", "110", "0.7"], "town.png"),
    "shopfront": (42, 5100, ["--capture-building", "cafe", "0", "26", "1.2"], "town.png"),
    "resident": (42, 5100, ["--capture-resident", "0", "--close"], "resident.png"),
    "night": (42, 3 * 1440 + 22 * 60, ["--capture-town", "640", "380", "300"], "town.png"),
    "midsummer": (42, 262900, ["--capture-town", "440", "370", "700"], "town.png"),
    "autumn": (42, 394000, ["--capture-town", "440", "370", "700"], "town.png"),
}

# Seconds each scene may run before it is reported as timed out. A debug build
# is slow to fast-forward and to load the wide views. Scenes not listed in
# TIMEOUTS get DEFAULT_TIMEOUT.
DEFAULT_TIMEOUT = 600
TIMEOUTS = {
    "autumn": 1200,  # minute 394000 takes far longer to simulate than 5100
}

def main():
    args = sys.argv[1:]
    exe, out = "target/debug/sim_preview.exe", "docs/visual"
    if exe.endswith(".exe") and os.name != "nt":
        exe = exe[: -len(".exe")]
    names = []
    while args:
        a = args.pop(0)
        if a == "--exe": exe = args.pop(0)
        elif a == "--out": out = args.pop(0)
        else: names.append(a)
    names = names or list(SCENES)
    pathlib.Path(out).mkdir(parents=True, exist_ok=True)
    bad = 0
    for name in names:
        seed, minute, extra, produced = SCENES[name]
        src = pathlib.Path("target") / produced
        src.unlink(missing_ok=True)
        try:
            r = subprocess.run([os.path.abspath(exe), str(seed), "--minute", str(minute), *extra],
                               capture_output=True, text=True, timeout=TIMEOUTS.get(name, DEFAULT_TIMEOUT))
        except subprocess.TimeoutExpired:
            bad += 1
            print(f"{name:10s} seed {seed} minute {minute}: FAIL (timed out)")
            continue
        log = r.stdout + r.stderr
        verdict = "ok"
        if "panicked" in log or r.returncode != 0:
            verdict = "FAIL (panic or nonzero exit)"
        elif not src.exists():
            verdict = "FAIL (no screenshot)"
        else:
            im = Image.open(src).convert("RGB")
            sd = sum(ImageStat.Stat(im).stddev) / 3
            if sd < 6:
                verdict = f"FAIL (image nearly uniform, stddev {sd:.1f})"
            im.resize((im.width // 2, im.height // 2), Image.LANCZOS).save(pathlib.Path(out) / f"{name}.png", optimize=True)
        bad += verdict != "ok"
        print(f"{name:10s} seed {seed} minute {minute}: {verdict}")
    sys.exit(1 if bad else 0)

main()
