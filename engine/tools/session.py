#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""What a play session says in numbers: python3 session.py <runtime.log> [another.log ...]

Reads the log and the frame times beside it (<log>.frames.txt). Loading and menus are left out: blocks marked as
startup and those whose median frame is under 10 ms. Compare two sessions only if the place, the route and the
settings were the same, and look at more than one of each: the city differs every time.
"""
import re
import sys
from pathlib import Path


def blocks(path):
    times = None
    for line in path.read_text(errors="replace").splitlines():
        if line.startswith("#"):
            if "startup=" in line:
                if times:
                    yield times
                times = None if "startup=1" in line else []
        elif times is not None and line.strip():
            times.append(int(line) / 1000)
    if times:
        yield times


def share(ordered, percent):
    return ordered[min(len(ordered) - 1, len(ordered) * percent // 100)]


def frames(path):
    kept = [b for b in blocks(path) if sorted(b)[len(b) // 2] >= 10]
    times = [t for b in kept for t in b]
    if not times:
        return {}
    ordered = sorted(times)
    steps = sorted(abs(a - b) for block in kept for a, b in zip(block, block[1:]))
    minutes = sum(times) / 60000
    return {
        "minutes": f"{minutes:.1f}",
        "fps": f"{1000 * len(times) / sum(times):.1f}",
        "frame ms p50/p95/p99/max": "/".join(f"{share(ordered, p):.1f}" for p in (50, 95, 99)) + f"/{ordered[-1]:.0f}",
        "step ms p50/p95": f"{share(steps, 50):.1f}/{share(steps, 95):.1f}" if steps else "-",
        "hitches a minute >50/>100 ms": "/".join(f"{sum(t > n for t in times) / minutes:.1f}" for n in (50, 100)),
    }


def log(path):
    raw = lost = 0
    last = {}
    waits = []
    for line in path.read_text(errors="replace").splitlines():
        line = re.sub(r"\x1b\[[0-9;]*m", "", line)
        if "SCUBA_RR_RAW_STAMP_VERDICT" in line:
            raw += 1
            lost += "raw=false" in line
        elif "SCUBA_RR_RAW_SURFACES" in line:
            last = {k: int(v) for k, v in re.findall(r"(\w+)=(\d+)", line)}
        elif "SCUBA_STREAM_WAITS" in line:
            waits.append(line.split("SCUBA_STREAM_WAITS")[1].strip())
    said = {}
    if raw:
        said["frames without raw reflections"] = f"{lost} of {raw} ({100 * lost / raw:.2f}%)"
    for what in ("water", "glass"):
        used, left = last.get(f"{what}_recorded", 0), last.get(f"{what}_dropped", 0)
        if used + left:
            said[f"{what} left out of the reflections"] = f"{left} of {used + left} frames ({100 * left / (used + left):.0f}%)"
    for n, wait in enumerate(waits[-5:], 1):
        said[f"streaming, late minute {n}"] = wait
    return said


def main(paths):
    for path in map(Path, paths):
        print(path.name)
        beside = Path(f"{path}.frames.txt")
        for what, value in {**(frames(beside) if beside.exists() else {}), **log(path)}.items():
            print(f"  {what:32} {value}")


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    main(sys.argv[1:])
