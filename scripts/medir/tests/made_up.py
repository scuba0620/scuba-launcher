# SPDX-License-Identifier: GPL-3.0-or-later
"""Made-up runs for the tests: a route of 30 blocks, each with its own cost, and a game with noise of three kinds."""
import math
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

from medir import stats  # noqa: E402

ZONES = [("dia", 9), ("vuelo", 12), ("noche", 9)]


def frames(rng, gain=0.0, run_noise=0.004, seconds=5.0, base_us=16000, hitches=0.004):
    """{(zone, block): [microseconds]}: `gain` is how much faster the program is (0.02: 2 % more fps)."""
    speed = (1 + gain) * math.exp(rng.gauss(0, run_noise))
    places = random.Random(7)  # the same city for every run
    out = {}
    for zone, count in ZONES:
        for k in range(count):
            cost = base_us * places.uniform(0.7, 1.5)
            times, left = [], seconds * 1e6
            while left > 0:
                us = cost / speed * math.exp(rng.gauss(0, 0.08))
                if rng.random() < hitches:
                    us *= rng.uniform(2, 5)
                times.append(int(us))
                left -= us
            out[zone, k] = times
    return out


def run(rng, name="run", **how):
    return stats.Run(name, frames(rng, **how))


def runs(rng, count, **how):
    return [run(rng, f"run {i}", **how) for i in range(count)]