# SPDX-License-Identifier: GPL-3.0-or-later
"""Reads the engine's frame time file (SUSPECT_FRAME_TIMES) and cuts the camera route out of it.

The file: a line `# settings <switches>`, then every 5 s a block that opens with
`# <s> startup=<0|1> made_in_play=<n> unix_ms=<clock at its end>` and holds one time in microseconds a line.
"""
import re
from collections import namedtuple

HEAD = re.compile(r"# \d+(?:\.\d+)? startup=([01])\b.*?\bmade_in_play=(\d+)\b.*?\bunix_ms=(\d+)\b")
# Seconds of the route one block of the statistics covers.
STEP = 5.0

Block = namedtuple("Block", "startup made_in_play unix_ms times")


def read(path):
    """The settings line's text and the blocks. A last line cut by a crash is left out."""
    with open(path, encoding="utf-8", errors="replace", newline="") as f:
        text = f.read()
    lines = text.split("\n")
    lines.pop()  # what follows the last line feed: nothing, or a torn line
    settings, blocks = "", []
    for n, line in enumerate(lines, 1):
        line = line.strip()
        if not line:
            continue
        if line.startswith("#"):
            m = HEAD.match(line)
            if m:
                blocks.append(Block(m[1] == "1", int(m[2]), int(m[3]), []))
            elif line.startswith("# settings"):
                settings = line[len("# settings"):].strip()
            continue
        if not line.isdigit() or not blocks:
            raise ValueError(f"{path}: line {n} is not a frame time")
        blocks[-1].times.append(int(line))
    return settings, blocks


def ends(blocks):
    """Every frame as (clock at its end in ms, microseconds, startup): counted back from each block's clock."""
    out = []
    for b in blocks:
        at, part = float(b.unix_ms), []
        for us in reversed(b.times):
            part.append((at, us, b.startup))
            at -= us / 1000
        out.extend(reversed(part))
    return out


def cut(blocks, zones, step=STEP):
    """The route's frames by place: {(zone, block): [microseconds]}.

    `zones` are dicts with name, start_ms, end_ms and seconds. The camera goes by the clock, so the time since the
    zone's start is the place on the route, and the same block of two runs shows the same stretch of the city.
    """
    frames = ends(blocks)
    out = {}
    at = 0
    for z in sorted(zones, key=lambda z: z["start_ms"]):
        count = max(1, int(z["seconds"] / step + 1e-6))
        mine = [[] for _ in range(count)]
        while at < len(frames) and frames[at][0] <= z["start_ms"]:
            at += 1
        i = at
        while i < len(frames) and frames[i][0] <= z["end_ms"]:
            k = int((frames[i][0] - z["start_ms"]) / 1000 / step)
            if k < count:
                mine[k].append(frames[i][1])
            i += 1
        at = i
        out.update({(z["name"], k): times for k, times in enumerate(mine)})
    return out


def made(blocks, zones):
    """The pipelines made while `zones` were flown: each block says how many had been made in play at its end."""
    total = 0
    for z in zones:
        before = max((b.made_in_play for b in blocks if b.unix_ms <= z["start_ms"]), default=0)
        total += max(0, next((b.made_in_play for b in blocks if b.unix_ms >= z["end_ms"]), blocks[-1].made_in_play) - before)
    return total


def whole(blocks, step=STEP):
    """Without a route: all that is not start-up, by the time since play began."""
    frames = [f for f in ends(blocks) if not f[2]]
    if not frames:
        return {}
    first = frames[0][0] - frames[0][1] / 1000
    count = int((frames[-1][0] - first) / 1000 / step)
    out = {("all", k): [] for k in range(count)}
    for end, us, _ in frames:
        k = int((end - first) / 1000 / step)
        if k < count:
            out["all", k].append(us)
    return out
