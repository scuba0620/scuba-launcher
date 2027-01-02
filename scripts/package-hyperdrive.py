#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Builds the package of Scuba Hyperdrive: the other developer's engine as it was released, with DLSS 5 and WorldSmith.

    package-hyperdrive.py <downloads> <out>

Every part comes from the address below and has to have the SHA-256 beside it; nothing in them is changed. What is not in
<downloads> yet is downloaded there. Writes <out>/<tag>.zip, <out>/<tag>-source.zip (the source of the parts under the
GPL) and <out>/hyper-release.json, which launcher/src-tauri/hyper-release.json has to be. Needs 7z.

The same parts give the same bytes: --check fails unless the package is the one that the launcher names.
"""
import hashlib
import json
import subprocess
import sys
import tempfile
import urllib.request
import zipfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
TAG = "hyperdrive-1"
HUB = "https://git.gtahub.st/"
GITHUB = "https://github.com/"
PARTS = {
    "engine.7z": (HUB + "recklessfish/cnf-v2/releases/download/v2027.01.01.10.14/cnf-ee424ca0e9.7z",
                  "300dce187989b66f324fe610236a0f3dbd07f81a77527418a548dc0d05726d62"),
    # The mod loader that engine needs for WorldSmith, 0.3.6.
    "avrt.dll": (GITHUB + "scarlettdoppler/cnf-loader/releases/download/v0.3.6/avrt.dll",
                 "b59ef6e5ad4816c9036a1188945492a0145035f356f0e540a64e16d2a0c13bc6"),
    "worldsmith.zip": (HUB + "WorldSmith/WorldSmithTrainerVI/releases/download/v2026.12.30/worldsmith-2026-12-30-39ebb6b.zip",
                       "4f90af350c62e0a0d1d0a95325c47e68f6469659f926f21f3560bb6c33c52b8d"),
    # DLSS 5 as DLSS5oneclick sets it up: ReShade with add-ons, the add-on and the model.
    "reshade.exe": ("https://reshade.me/downloads/ReShade_Setup_6.8.0_Addon.exe",
                    "afe4c8f13048306307983b8b3d41d5bf00a86820440b0e57dea10950e1176445"),
    "reshade-license.md": ("https://raw.githubusercontent.com/crosire/reshade/v6.8.0/LICENSE.md",
                           "237ded5b8344f820113efab1e65e91e1f159d9202c5b4856606a0590d3ffdab0"),
    "renodx.zip": (GITHUB + "RankFTW/rhi-repo/releases/download/renodx-dlss5-10.8.0/renodx-dlss5_10.8.0.zip",
                   "faba7814fa90b6b21786c98a45732dbe80f01fa36745c46324472e14ac0f440d"),
    "model.zip": (GITHUB + "RankFTW/rhi-repo/releases/download/dlssnr-310.8.SF-v2/nvngx_dlssnr_310.8.SF-v2.zip",
                  "1da35941894994eb087e017577829e492454e9bae3a6a9397027069ceb74955c"),
    "loader-source.zip": (GITHUB + "scarlettdoppler/cnf-loader/archive/refs/tags/v0.3.6.zip",
                          "d2ef72509fb4a9136208ccce682996f737662542fd4f5a385de16072fc10a617"),
    "worldsmith-source.zip": (HUB + "WorldSmith/WorldSmithTrainerVI/archive/v2026.12.30.zip",
                              "f4cb499df6c51c6a3d8776b0422885fd8271d436ef7fad5d3657c8ebb850ea3a"),
}
# The one date every entry gets, so that the same parts give the same ZIP.
DATE = (2027, 1, 1, 0, 0, 0)


def sha256(path: Path) -> str:
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def fetch(folder: Path) -> dict[str, Path]:
    folder.mkdir(parents=True, exist_ok=True)
    out = {}
    for name, (url, wanted) in PARTS.items():
        path = folder / name
        if not path.is_file():
            part = path.with_suffix(path.suffix + ".part")
            ask = urllib.request.Request(url, headers={"User-Agent": "scuba-package"})
            with urllib.request.urlopen(ask, timeout=120) as answer, part.open("wb") as f:
                while block := answer.read(1 << 20):
                    f.write(block)
            part.rename(path)
        if (found := sha256(path)) != wanted:
            sys.exit(f"{name} is not the file that was checked: {found}\n{url}")
        out[name] = path
    return out


def one(archive: Path, name: str) -> bytes:
    with zipfile.ZipFile(archive) as z:
        return z.read(name)


def write(path: Path, files: dict[str, bytes | Path]) -> None:
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for name, what in sorted(files.items()):
            info = zipfile.ZipInfo(name, DATE)
            info.compress_type = zipfile.ZIP_STORED if name.endswith(".zip") else zipfile.ZIP_DEFLATED
            info.create_system = 0
            z.writestr(info, what.read_bytes() if isinstance(what, Path) else what)


def main() -> None:
    args = [a for a in sys.argv[1:] if a != "--check"]
    if len(args) != 2:
        sys.exit(__doc__)
    parts, out = fetch(Path(args[0])), Path(args[1])
    out.mkdir(parents=True, exist_ok=True)
    texts = REPO / "hyperdrive"
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run(["7z", "x", "-y", "-bso0", "-bsp0", f"-o{tmp}", str(parts["engine.7z"].resolve())], check=True)
        (root,) = Path(tmp).iterdir()
        files: dict[str, bytes | Path] = {p.relative_to(root).as_posix(): p for p in root.rglob("*") if p.is_file()}
        added = {
            "bin/avrt.dll": parts["avrt.dll"],
            "bin/mods/worldsmith.dll": one(parts["worldsmith.zip"], "worldsmith/worldsmith.dll"),
            "bin/dxgi.dll": one(parts["reshade.exe"], "ReShade64.dll"),
            "bin/renodx-dlss5.addon64": one(parts["renodx.zip"], "renodx-dlss5.addon64"),
            "bin/nvngx_dlssnr.dll": one(parts["model.zip"], "nvngx_dlssnr.dll"),
            "bin/ReShade.ini": texts / "ReShade.ini",
            "NOTICE.md": texts / "NOTICE.md",
            "licenses/worldsmith/LICENSE": one(parts["worldsmith.zip"], "worldsmith/LICENSE"),
            "licenses/worldsmith/NOTICE.md": one(parts["worldsmith.zip"], "worldsmith/NOTICE.md"),
            "licenses/mod-loader/LICENSE": one(parts["loader-source.zip"], "cnf-loader-0.3.6/LICENSE"),
            "licenses/reshade/LICENSE.md": parts["reshade-license.md"],
        }
        if both := files.keys() & added.keys():
            sys.exit(f"The engine brings these already: {sorted(both)}")
        package = out / f"{TAG}.zip"
        write(package, files | added)
    write(out / f"{TAG}-source.zip", {n: parts[n] for n in ("loader-source.zip", "worldsmith-source.zip")})
    repo = next(line.strip() for line in (REPO / "launcher/src-tauri/update-repo.txt").read_text().splitlines() if line.strip() and not line.startswith("#"))
    release = {"tag": TAG, "url": f"https://github.com/{repo}/releases/download/{TAG}/{TAG}.zip",
               "size": package.stat().st_size, "sha256": sha256(package)}
    (out / "hyper-release.json").write_text(json.dumps(release, indent=2) + "\n")
    print(json.dumps(release, indent=2))
    if "--check" in sys.argv and release != json.loads((REPO / "launcher/src-tauri/hyper-release.json").read_text()):
        sys.exit("This is not the package that launcher/src-tauri/hyper-release.json names")


if __name__ == "__main__":
    main()
