#!/usr/bin/env python3
"""Builds the online phone's page.

    python -I phone/build.py <sky_phone checkout> <output folder>

The page is ours (phone/src) on Sky Phone's interface kit, fonts and frame (GPL-3.0, see
CREDITS.md), taken from a checkout of https://github.com/sky-systems/sky_phone at the commit below
whose frontend/node_modules is installed (`pnpm install --ignore-scripts`).
"""

import os
import shutil
import subprocess
import sys
from pathlib import Path

COMMIT = "21a28be"
HERE = Path(__file__).resolve().parent
WORK = HERE.parent / "target" / "phone"
KIT = [
    "src/ui",
    "src/utils/scrollRail.ts",
    "src/utils/phoneViewportGeometry.ts",
    "src/assets/fonts",
    "src/assets/img/frames/black.webp",
]


def main() -> None:
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    sky, out = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    head = subprocess.run(
        ["git", "-C", str(sky), "rev-parse", "HEAD"], capture_output=True, text=True, check=True
    ).stdout.strip()
    if not head.startswith(COMMIT):
        sys.exit(f"{sky} is at {head[:7]}, not {COMMIT}")
    front, modules = sky / "frontend", WORK / "node_modules"
    WORK.mkdir(parents=True, exist_ok=True)
    shutil.rmtree(WORK / "src", ignore_errors=True)
    shutil.copytree(HERE / "src", WORK / "src")
    for name in ("index.html", "vite.config.ts"):
        shutil.copy2(HERE / name, WORK / name)
    for part in KIT:
        src, dst = front / part, WORK / part
        dst.parent.mkdir(parents=True, exist_ok=True)
        (shutil.copytree if src.is_dir() else shutil.copy2)(src, dst)
    logo = HERE.parent / "launcher" / "apps" / "seventh" / "assets" / "images" / "logo-7th.png"
    shutil.copy2(logo, WORK / "src" / "assets" / logo.name)
    if not modules.exists():
        if os.name == "nt":
            subprocess.run(["cmd", "/c", "mklink", "/J", str(modules), str(front / "node_modules")], check=True)
        else:
            modules.symlink_to(front / "node_modules", target_is_directory=True)
    vite = front / "node_modules" / "vite" / "bin" / "vite.js"
    subprocess.run(["node", str(vite), "build", "--logLevel", "warn"], cwd=WORK, check=True)
    built = WORK / "dist"
    if out.exists() and not (out / "index.html").is_file():
        sys.exit(f"{out} is there and is not a phone page")
    shutil.rmtree(out, ignore_errors=True)
    shutil.copytree(built, out)
    print(f"{out}: {sum(f.stat().st_size for f in out.rglob('*') if f.is_file()) // 1024} KB")


main()
