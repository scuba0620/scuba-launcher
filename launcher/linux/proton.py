#!/usr/bin/env python3
"""SUSPECT 2.0.1 experimental per-process NVIDIA profile. Python 3.9+."""
import argparse
import hashlib
import os
from pathlib import Path
import sys
import zipfile

# Same SDK 2.14.16 files and license notices as the Windows importer.
FILES = [
    ["bin/x64/nvngx_dlss.dll", "dlss/nvngx_dlss.dll", 58956912, "d00b5b0ab29c3ca101b70c3a5ecb3a01b7ef33766a3383a28a18623083e6123e"],
    ["bin/x64/nvngx_dlssg.dll", "streamline/nvngx_dlssg.dll", 7506544, "8d59d49b36410dd6b62fef2503a5871d347415bd85d943fa0848563a95dd50c7"],
    ["bin/x64/sl.interposer.dll", "streamline/sl.interposer.dll", 652928, "b1d7395aebd7b9722841d64dcf7433680020b6a8e421f851c16d5ba0c2182edf"],
    ["bin/x64/sl.common.dll", "streamline/sl.common.dll", 843904, "38eea3b4209afc455636ea372b5933d65fcc13becec6c84d101dcfc4d8648f75"],
    ["bin/x64/sl.dlss.dll", "streamline/sl.dlss.dll", 422016, "18871eea87c90345da97d8109faa81ea7d5840e8d99b51b55b0e46cfa177f84e"],
    ["bin/x64/sl.dlss_g.dll", "streamline/sl.dlss_g.dll", 637056, "3ed9538df724993bea8a050195a6a78b9c8c8a566d5b05ade477aab3c390e90f"],
    ["bin/x64/sl.reflex.dll", "streamline/sl.reflex.dll", 388736, "443577e869352436ff7ec8f4d9c90418d3e95368436ce219261e0f4f07a38122"],
    ["bin/x64/sl.pcl.dll", "streamline/sl.pcl.dll", 360064, "5698c38e722318681f215c9fe68e45b9bedd51378acc699d8eee26e961e57770"],
    ["bin/x64/nvngx_dlss.license.txt", "dlss/nvngx_dlss.license.txt", 26727, "3027f23ca5a46dd9cb8183fbd522983a86f64d7daac5982912bf9f214671f294"],
    ["license.txt", "streamline/license.txt", 1591, "7b6f23e7d6f3ad6292f9308d2b42cdc3d82ae4e9b2abb55f230279d83bedd43d"],
    ["bin/x64/reflex.license.txt", "streamline/reflex.license.txt", 20504, "ebf83c07fb3b2939908c3795d887afde3161c89a28ba391724efc784ce1bdabe"],
    ["bin/x64/nvngx_dlssd.dll", "dlss/nvngx_dlssd.dll", 48343664, "b49435ae346f227feafe7bbe937d88277ea0ee7323975ec06488f377fdb46cee"],
]


def profile(previous, compiler=False, wayland=False, legacy_hdr=False, trees=False):
    env = dict(previous)
    drs = [x for x in env.get("DXVK_NVAPI_DRS_SETTINGS", "").split(",")
           if x and x.partition("=")[0].strip().lower() != "0x001abc0f"]
    env["PROTON_ENABLE_NVAPI"] = "1"
    env["DXVK_NVAPI_DRS_SETTINGS"] = ",".join(drs + ["0x001ABC0F=0x80000000"])
    if compiler:
        rules = []
        for rule in env.get("WINEDLLOVERRIDES", "").split(";"):
            names, sep, modes = rule.partition("=")
            keep = [n for n in names.split(",") if n.strip().lower() not in ("d3dcompiler_47", "d3dcompiler_47.dll")]
            if names and keep:
                rules.append(",".join(keep) + sep + modes)
        env["WINEDLLOVERRIDES"] = ";".join(rules + ["d3dcompiler_47=n"])
    if wayland or legacy_hdr:
        env["PROTON_ENABLE_WAYLAND"] = "1"
    if legacy_hdr:
        env.update(PROTON_ENABLE_HDR="1", DXVK_HDR="1")
    if trees:
        env["SUSPECT_ALLOW_TREE_TESSELLATION"] = "1"
    return env


def install_sdk(archive, engine):
    """Check all pins and destinations before creating any files. Never overwrite."""
    root = engine.resolve(strict=True)
    if not (root / "victory-suspect.exe").is_file():
        raise ValueError("Select the extracted engine folder containing victory-suspect.exe")
    pending = []
    with zipfile.ZipFile(archive) as sdk:
        for entry, name, size, digest in FILES:
            matches = [z for z in sdk.infolist() if z.filename == entry or z.filename.endswith("/" + entry)]
            if len(matches) != 1 or matches[0].file_size != size:
                raise ValueError("Missing, ambiguous or wrong SDK file: " + entry)
            data = sdk.read(matches[0])
            if hashlib.sha256(data).hexdigest() != digest:
                raise ValueError("Unexpected SDK digest: " + entry)
            dest = root / name
            if dest.resolve() != dest or dest.is_symlink():
                raise ValueError("Use a regular installation directory: " + name)
            if dest.exists():
                if dest.stat().st_size != size or hashlib.sha256(dest.read_bytes()).hexdigest() != digest:
                    raise ValueError("Existing file differs. Use a fresh engine folder: " + name)
            else:
                pending.append((dest, data))
    for dest, data in pending:
        dest.parent.mkdir(parents=True, exist_ok=True)
        with dest.open("xb") as f:
            f.write(data)
    print(f"Verified {len(FILES)} SDK files including notices. Installed {len(pending)}.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sdk", type=Path, help="Local Streamline 2.14.16 SDK ZIP")
    parser.add_argument("--engine", type=Path, help="Extracted 2.0.1 engine directory for --sdk")
    parser.add_argument("--native-compiler", action="store_true", help="Requires d3dcompiler_47 installed in the same Wine prefix")
    parser.add_argument("--wayland", action="store_true", help="Use Wayland on supported Proton builds")
    parser.add_argument("--legacy-hdr", action="store_true", help="Community Wayland HDR overrides for older builds only")
    parser.add_argument("--trees", action="store_true", help="Allow the tree tessellation setting. May cause flicker.")
    parser.add_argument("--preview", action="store_true", help="Print changes without installing or launching")
    parser.add_argument("command", nargs=argparse.REMAINDER, help="-- followed by your existing Proton command")
    a = parser.parse_args()
    cmd = a.command[1:] if a.command[:1] == ["--"] else a.command
    if bool(a.sdk) != bool(a.engine):
        parser.error("--sdk and --engine must be used together")
    env = profile(os.environ, a.native_compiler, a.wayland, a.legacy_hdr, a.trees)
    if a.preview:
        for key, value in env.items():
            if os.environ.get(key) != value:
                print(f"{key}={value}")
        return
    if not sys.platform.startswith("linux") or os.geteuid() == 0:
        parser.error("Use a regular Linux account without sudo")
    if a.sdk:
        install_sdk(a.sdk, a.engine)
    if cmd:
        os.execvpe(cmd[0], cmd, env)
    elif not a.sdk:
        parser.error("Pass your Proton command after --, or use --preview")


if __name__ == "__main__":
    main()
