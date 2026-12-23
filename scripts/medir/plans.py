# SPDX-License-Identifier: GPL-3.0-or-later
"""What runs when: the order of the runs of each plan, and the camera route they fly."""
import math
import random
import re
from pathlib import Path

ROUTES = Path(__file__).with_name("routes")
# The first pass over the route is thrown away: it fills the card's memory and Windows' file cache.
WARM = "calentar-"
# The 12-run design of Plackett and Burman: any two of its 11 columns meet all four ways three times each.
GENERATOR = "++-+++---+-"


def plackett_burman(count):
    """12 rows of +1 (on) and -1 (off) for up to 11 switches."""
    if not 1 <= count <= 11:
        raise ValueError("the mixed plan takes from 1 to 11 switches")
    signs = [1 if c == "+" else -1 for c in GENERATOR]
    return [[signs[(j - i) % 11] for j in range(count)] for i in range(11)] + [[-1] * count]


def mixed_order(count, seed, tries=5000):
    """The rows of `plackett_burman` in an order drawn at random, the best of `tries`: a PC that gets slower or faster
    during the night looks like the effect of a switch that is on mostly at one end, and any one order drawn at random
    has such a switch. What drift is left goes, as far as it can, to the columns that no switch uses."""
    rows, rng, best = plackett_burman(count), random.Random(seed), None
    middle = (len(rows) - 1) / 2
    line = [i - middle for i in range(len(rows))]
    bend = [v * v for v in line]
    bend = [v - sum(bend) / len(bend) for v in bend]
    # A steady drift counts whole; one that turns back half way, half.
    trends = [[weight * v / math.sqrt(sum(x * x for x in trend) * len(rows)) for v in trend] for weight, trend in ((1, line), (0.5, bend))]
    for _ in range(tries):
        rng.shuffle(rows)
        worst = max(abs(sum(v * r[j] for v, r in zip(t, rows))) for t in trends for j in range(count))
        if best is None or worst < best[0] - 1e-12:
            best = worst, list(rows)
    return best[1]


def balanced(names, times):
    """Every name `times` times, there and back again (A B B A), so that a slow change of the PC during the night
    weighs the same on all. Each round starts with another name."""
    out = []
    for r in range(times // 2):
        turn = names[r % len(names):] + names[:r % len(names)]
        out += turn + turn[::-1]
    if times % 2:
        out += names
    return out


# ---- The route ----

def parse_route(text):
    """The zones of a route file as the engine reads them (engine\\apps\\suspect\\src\\bench_route.rs)."""
    zones, settle = [], 3.0
    for n, line in enumerate(text.splitlines(), 1):
        words = line.split("#")[0].split()
        if not words:
            continue
        key, rest = words[0], words[1:]
        try:
            if key == "zone":
                zones.append({"name": rest[0], "seconds": float(rest[1]) if len(rest) > 1 else None, "settle": None, "points": []})
            elif key == "settle":
                if zones:
                    zones[-1]["settle"] = float(rest[0])
                else:
                    settle = float(rest[0])
            elif key == "point":
                x = [float(v) for v in rest]
                if len(x) != 6:
                    raise ValueError
                zones[-1]["points"].append(x)
            elif key in ("clock", "weather"):
                zones[-1]  # they belong to a zone
            elif key not in ("route", "start", "fov"):
                raise ValueError
        except (ValueError, IndexError):
            raise ValueError(f"route line {n}: {line.strip()}") from None
    for z in zones:
        times = [p[0] for p in z["points"]]
        if len(times) < 2 or times != sorted(times):
            raise ValueError(f"zone {z['name']}: at least two points, in order of time")
        z["seconds"] = z["seconds"] or times[-1]
        z["settle"] = settle if z["settle"] is None else z["settle"]
    if not zones:
        raise ValueError("the route has no zones")
    return zones


def join_routes(files, passes, start):
    """One route from the route files, flown `passes` times; all passes but the last are for warming up."""
    parts = [Path(f).read_text(encoding="utf-8") for f in files]
    out = [f"route medir\nstart {start}\nfov 50\n"]
    for p in range(passes):
        warm = f"{WARM}{p + 1}-" if p + 1 < passes else ""
        for text in parts:
            for line in text.splitlines():
                line = line.split("#")[0].rstrip()
                if line and not line.startswith(("route", "start", "fov")):
                    out.append(re.sub(r"^zone\s+", f"zone {warm}", line) + "\n")
    text = "".join(out)
    names = [z["name"] for z in parse_route(text)]
    if len(set(names)) != len(names):
        raise ValueError("two zones of the route have the same name")
    return text
