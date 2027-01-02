#!/usr/bin/env python3
"""Builds the homes' page: the interior editor's panels, the lists and a home's card.

    python -I home/build.py <sky_phone checkout> <output folder>

The page is ours. The checkout is the one phone/build.py takes: its frontend/node_modules (Vue,
Vite, the Lucide icons) and its Inter font (OFL-1.1). See CREDITS.md.

Checked with a built page by home/test/photo.cjs: a photo keeps what is written.
"""

import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
WORK = HERE.parent / "target" / "home"
FONT = "src/assets/fonts/InterVariable.woff2"


def main() -> None:
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    front, out = Path(sys.argv[1]).resolve() / "frontend", Path(sys.argv[2]).resolve()
    modules = WORK / "node_modules"
    WORK.mkdir(parents=True, exist_ok=True)
    shutil.rmtree(WORK / "src", ignore_errors=True)
    shutil.copytree(HERE / "src", WORK / "src")
    for name in ("index.html", "vite.config.ts"):
        shutil.copy2(HERE / name, WORK / name)
    logo = HERE.parent / "launcher" / "apps" / "seventh" / "assets" / "images" / "logo-7th.png"
    (WORK / "src" / "assets").mkdir(exist_ok=True)
    for asset in (front / FONT, logo):
        shutil.copy2(asset, WORK / "src" / "assets" / asset.name)
    if not modules.exists():
        if os.name == "nt":
            subprocess.run(["cmd", "/c", "mklink", "/J", str(modules), str(front / "node_modules")], check=True)
        else:
            modules.symlink_to(front / "node_modules", target_is_directory=True)
    vite = front / "node_modules" / "vite" / "bin" / "vite.js"
    subprocess.run(["node", str(vite), "build", "--logLevel", "warn"], cwd=WORK, check=True)
    if out.exists() and not (out / "index.html").is_file():
        sys.exit(f"{out} is there and is not a homes' page")
    shutil.rmtree(out, ignore_errors=True)
    shutil.copytree(WORK / "dist", out)
    print(f"{out}: {sum(f.stat().st_size for f in out.rglob('*') if f.is_file()) // 1024} KB")


main()
