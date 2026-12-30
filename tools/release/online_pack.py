#!/usr/bin/env python3
"""Makes the archive of the online mode that the launcher installs on demand.

    python -I tools/release/online_pack.py <version> <7th.exe with the online feature> <larp_runtime.dll with it> <phone page> <homes' page> <output folder>

The archive, `online-<version>-windows-x64.zip`, holds `bin/7th.exe`,
`bin/native-tools/larp_runtime.dll`, `bin/phone/`, `bin/home/`
and `bin/online.json`, the list `launcher/apps/seventh/src/pack.rs` reads. Its name must not start
with `7th-`: the updater of 0.9.6 would take it for the program.
"""

import hashlib
import json
import sys
import zipfile
from pathlib import Path


def main() -> None:
    if len(sys.argv) != 7:
        sys.exit(__doc__)
    version, engine, runtime, phone, home, out = sys.argv[1], *map(Path, sys.argv[2:])
    data, library = engine.read_bytes(), runtime.read_bytes()
    for path, held in ((engine, data), (runtime, library)):
        if b"online: armed" not in held and b"larp_online" not in held:
            sys.exit(f"{path} is a story engine")
    files = {}
    for name, page in (("phone", phone), ("home", home)):
        if not (page / "index.html").is_file():
            sys.exit(f"{page} is not the {name} page")
        files |= {f"bin/{name}/{p.relative_to(page).as_posix()}": p for p in sorted(page.rglob("*")) if p.is_file()}
    listed = {"version": version, "engine_sha256": hashlib.sha256(data).hexdigest(), "runtime_sha256": hashlib.sha256(library).hexdigest(), "files": list(files)}
    # `0.9.7+5` in the files is 0.9.7.5 to people.
    target = out / f"online-{version.replace('+', '.')}-windows-x64.zip"
    with zipfile.ZipFile(target, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as pack:
        pack.writestr("bin/7th.exe", data)
        pack.writestr("bin/native-tools/larp_runtime.dll", library)
        for name, path in files.items():
            pack.write(path, name)
        pack.writestr("bin/online.json", json.dumps(listed, indent=1))
    print(f"{target}: {target.stat().st_size} bytes, {len(files)} page files")


if __name__ == "__main__":
    main()
