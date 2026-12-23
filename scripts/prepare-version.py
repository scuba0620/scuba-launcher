"""Prepare tracked version fields for a release. Never commit, tag or push."""
import argparse
import json
import os
from pathlib import Path
import re
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / ".github/ci"))
from release_files import TAG, check, version


def prepare(target):
    os.chdir(ROOT)
    old = version()[1:]
    check(TAG.fullmatch("v" + target) and len(target) < 64, "Use a version such as 1.2.0 or 1.2.0-beta.1")
    check(target != old, "This version is already set")
    changes = {}

    def replace(name, pattern, count):
        path = Path(name)
        original = path.read_text(encoding="utf-8")
        new, total = re.subn(pattern + re.escape(old) + r'(?=")', lambda m: m[1] + target, original, flags=re.M)
        check(total == count, f"Unexpected layout in {name}")
        changes[path] = new

    for folder in ("engine", "launcher/src-tauri"):
        replace(folder + "/Cargo.toml", r'^(version = ")', 1)
        lock = folder + "/Cargo.lock"
        packages = tomllib.loads(Path(lock).read_text(encoding="utf8"))["package"]
        local = [re.escape(p["name"]) for p in packages if "source" not in p and p["version"] == old]
        check(local, f"No local crates found in {lock}")
        replace(lock, r'^(name = "(?:' + "|".join(local) + r')"\nversion = ")', len(local))

    for name in ("launcher/src-tauri/tauri.conf.json", "launcher/package.json", "launcher/package-lock.json"):
        path = Path(name)
        original = path.read_text(encoding="utf-8")
        data = json.loads(original)
        data["version"] = target
        if name.endswith("package-lock.json"):
            data["packages"][""]["version"] = target
        new = original.replace(f'"version": "{old}"', f'"version": "{target}"', 2 if "package-lock" in name else 1)
        check(json.loads(new) == data, f"Unexpected layout in {name}")
        changes[path] = new

    for path, text in changes.items():
        path.write_text(text, encoding="utf-8", newline="\n")
        print(path)
    print(f"Prepared {version()}. Review these files before committing to main.")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("version", help="e.g. 1.2.0-beta.1")
    prepare(cli.parse_args().version.removeprefix("v"))
