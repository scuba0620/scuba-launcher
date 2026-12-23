# SPDX-License-Identifier: GPL-3.0-or-later
"""The statistics of pgo-compare.py, with Python's own library only.

What is compared is one number per run (never one per frame: the frames of a run are not independent), as a
logarithm, so that a difference is a proportion. Two things make it uncertain and both go into every interval:
  - the place: the route's blocks are drawn again and again, the same ones for every run (paired by route position);
  - the run: the same program started twice does not give the same number. Its size comes from runs of the same
    program with the same switches, as Student's t with the freedom those runs give.
"""
import math
import random
import statistics

# What is said of a run. The first three are frames per second (more is better), the last a part of the frames.
METRICS = ("avg", "low1", "low01", "long")
BETTER, WORSE, SAME = "better", "worse", "no difference that can be seen"
REPS = 2000
# Draws of the run's noise for each draw of the route's blocks.
DRAWS = 4


class Run:
    """One run's frames by route block, ready to be drawn from many times."""

    def __init__(self, name, blocks):
        self.name = name
        self.blocks = {k: sorted(v) for k, v in blocks.items()}
        every = sorted(us for v in self.blocks.values() for us in v)
        if not every:
            raise ValueError(f"{name}: no frames of the route")
        self.median = every[len(every) // 2]
        # The slowest tenth of the run holds the slowest 1 % of almost any draw of its blocks; the rest is only counted.
        line = every[int(len(every) * 0.9)]
        self.tail = {k: [us for us in v if us >= line] for k, v in self.blocks.items()}
        self.time = {k: sum(v) for k, v in self.blocks.items()}
        self.count = {k: len(v) for k, v in self.blocks.items()}

    def long_over(self, limit):
        return {k: sum(us > limit for us in v) for k, v in self.blocks.items()}

    def numbers(self, picks, long):
        """The four numbers over the blocks `picks`: logarithms of fps for the first three, a share for the last."""
        n = sum(self.count[k] for k in picks)
        tail = []
        for k in picks:
            tail += self.tail[k]
        if len(tail) < max(1, n // 100):  # the few blocks with the slow frames were not drawn: then all of them
            tail = [us for k in picks for us in self.blocks[k]]
        tail.sort(reverse=True)
        low = [math.log(1e6 * c / sum(tail[:c])) for c in (max(1, n // 100), max(1, n // 1000))]
        return (math.log(1e6 * n / sum(self.time[k] for k in picks)), *low, sum(long[k] for k in picks) / n)


# ---- Student's t (Numerical Recipes' continued fraction of the incomplete beta function) ----

def _fraction(a, b, x):
    c, d = 1.0, 1 / max(1 - (a + b) * x / (a + 1), 1e-300)
    h = d
    for m in range(1, 400):
        for top in (m * (b - m) * x / ((a + 2 * m - 1) * (a + 2 * m)),
                    -(a + m) * (a + b + m) * x / ((a + 2 * m) * (a + 2 * m + 1))):
            d = 1 + top * d
            d = 1 / (d if abs(d) > 1e-300 else 1e-300)
            c = 1 + top / c
            c = c if abs(c) > 1e-300 else 1e-300
            h *= d * c
        if abs(d * c - 1) < 1e-14:
            break
    return h


def t_cdf(t, dof):
    x = dof / (dof + t * t)
    a, b = dof / 2, 0.5
    if x <= 0 or x >= 1:
        return 0.5 if x >= 1 else float(t > 0)
    front = math.exp(math.lgamma(a + b) - math.lgamma(a) - math.lgamma(b) + a * math.log(x) + b * math.log(1 - x))
    part = front * _fraction(a, b, x) / a if x < (a + 1) / (a + b + 2) else 1 - front * _fraction(b, a, 1 - x) / b
    return 1 - part / 2 if t > 0 else part / 2


def t_quantile(p, dof):
    lo, hi = 0.0, 1e4
    for _ in range(100):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if t_cdf(mid, dof) < p else (lo, mid)
    return hi


# ---- Noise between runs ----

class Noise:
    """How much a number changes between runs that should be equal: deviation per metric, and its freedom."""

    def __init__(self, squares, dof):
        self.dof = dof
        self.sd = {m: math.sqrt(s / dof) if dof else None for m, s in squares.items()}

    @classmethod
    def of(cls, groups, limit=None):
        """From groups of runs, each of one program with the same switches. None when no group has two."""
        groups = [g for g in groups if len(g) > 1]
        if not groups:
            return None
        squares, dof = dict.fromkeys(METRICS, 0.0), 0
        for g in groups:
            picks = common(g)
            limit_ = limit or long_limit(g)
            rows = [r.numbers(picks, r.long_over(limit_)) for r in g]
            for m, column in zip(METRICS, zip(*rows)):
                mean = statistics.fmean(column)
                squares[m] += sum((v - mean) ** 2 for v in column)
            dof += len(g) - 1
        return cls(squares, dof)

    def plus(self, squares, dof):
        """With the squares of something else that shows the same noise."""
        return Noise({m: squares[m] + self.dof * (self.sd[m] or 0) ** 2 for m in METRICS}, self.dof + dof)

    def least(self, metric, scale, alpha=0.05):
        """The smallest difference that runs of the same program do not show by themselves."""
        return t_quantile(1 - alpha / 2, self.dof) * self.sd[metric] * scale


def common(runs):
    """The route blocks every run has, in order."""
    keys = set.intersection(*(set(k for k, n in r.count.items() if n) for r in runs))
    if not keys:
        raise ValueError("the runs have no part of the route in common")
    return sorted(keys)


def long_limit(runs):
    """A frame is long when it takes more than twice the usual one of all the runs compared."""
    return 2 * statistics.fmean(r.median for r in runs)


def draws(runs, reps, rng, limit):
    """The four numbers of every run over the whole route, and over `reps` draws of its blocks, zone by zone."""
    picks = common(runs)
    zones = {}
    for k in picks:
        zones.setdefault(k[0], []).append(k)
    long = [r.long_over(limit) for r in runs]
    whole = [r.numbers(picks, l) for r, l in zip(runs, long)]
    drawn = []
    for _ in range(reps):
        chosen = [k for z in zones.values() for k in rng.choices(z, k=len(z))]
        drawn.append([r.numbers(chosen, l) for r, l in zip(runs, long)])
    return whole, drawn


def _t(rng, dof):
    return rng.gauss(0, 1) / math.sqrt(rng.gammavariate(dof / 2, 2) / dof)


def _interval(values, alpha):
    values = sorted(values)
    cut = alpha / 2 * (len(values) - 1)
    return values[int(cut)], values[len(values) - 1 - int(cut)]


def percent(metric, d):
    """A difference as people read it: per cent of the frames per second, or points of the share of frames."""
    return 100 * (d if metric == "long" else math.exp(d) - 1)


def _verdict(metric, d, lo, hi, least):
    if least is None or abs(d) < least or lo <= 0 <= hi:
        return SAME
    return BETTER if (d > 0) != (metric == "long") else WORSE


def _weighed(whole, drawn, weights, spread, noise, floor, rng, looks=1):
    """Differences that are a weighed sum of the runs' numbers. `spread[j]`: how a run's noise reaches difference j.
    With several `looks` the intervals are wider, so that all of them hold together 95 times in 100."""
    out = []
    for w, scale in zip(weights, spread):
        row = {}
        for i, metric in enumerate(METRICS):
            def value(rows):
                return sum(a * r[i] for a, r in zip(w, rows))
            d = value(whole)
            sd = noise.sd[metric] * scale if noise else 0.0
            values = [value(rows) + (sd * _t(rng, noise.dof) if sd else 0.0) for rows in drawn for _ in range(DRAWS if sd else 1)]
            lo, hi = _interval(values, 0.05 / looks)
            least = floor.least(metric, scale) if floor else None
            row[metric] = {
                "difference": percent(metric, d), "low": percent(metric, lo), "high": percent(metric, hi),
                "least_believed": None if least is None else percent(metric, least),
                "verdict": _verdict(metric, d, lo, hi, least),
            }
            row[metric]["low_alone"], row[metric]["high_alone"] = (percent(metric, v) for v in _interval(values, 0.05))
        out.append(row)
    return out


def side(whole):
    """A group of runs as people read it."""
    mean = [statistics.fmean(c) for c in zip(*whole)]
    return {"runs": len(whole), "avg_fps": math.exp(mean[0]), "low1_fps": math.exp(mean[1]),
            "low01_fps": math.exp(mean[2]), "long_percent": 100 * mean[3]}


def compare(a, b, same=None, others=(), reps=REPS, seed=1):
    """`b` against `a`. `same`: the runs of the plan that measures the noise. `others`: more groups of equal runs."""
    runs = a + b
    limit = long_limit(runs)
    scale = math.sqrt(1 / len(a) + 1 / len(b))
    noise = Noise.of([same or [], a, b, *others], limit)
    floor = Noise.of([same or []], limit) or noise
    weights = [-1 / len(a)] * len(a) + [1 / len(b)] * len(b)
    rng = random.Random(seed)
    whole, drawn = draws(runs, reps, rng, limit)
    (row,) = _weighed(whole, drawn, [weights], [scale], noise, floor, rng)
    return {"a": side(whole[:len(a)]), "b": side(whole[len(a):]), "long_over_ms": limit / 1000,
            "noise_measured": bool(floor), "metrics": row, "verdict": row["avg"]["verdict"]}


# ---- Many switches at once ----

def solve(rows, names):
    """For y = mean + sum(x * effect / 2), x = +1 or -1: the weights that give the mean and each effect from the
    runs' numbers, and how a run's noise reaches each effect. None when the runs left cannot tell the switches apart."""
    x = [[1.0, *r] for r in rows]
    p = len(names) + 1
    square = [[sum(r[i] * r[j] for r in x) for j in range(p)] + [float(i == j) for j in range(p)] for i in range(p)]
    for i in range(p):
        top = max(range(i, p), key=lambda r: abs(square[r][i]))
        if abs(square[top][i]) < 1e-9:
            return None
        square[i], square[top] = square[top], square[i]
        lead = square[i][i]
        square[i] = [v / lead for v in square[i]]
        for r in range(p):
            if r != i and square[r][i]:
                f = square[r][i]
                square[r] = [v - f * w for v, w in zip(square[r], square[i])]
    inverse = [r[p:] for r in square]
    weights = [[(2 if j else 1) * sum(inverse[j][k] * r[k] for k in range(p)) for r in x] for j in range(p)]
    return weights, [2 * math.sqrt(inverse[j][j]) for j in range(1, p)]


def mixed(runs, rows, names, same=None, others=(), reps=REPS, seed=1):
    """The effect of each switch in runs that mix them. The intervals are corrected for the many that are looked at
    (Bonferroni); `low_alone` and `high_alone` are without that: enough to try a switch again, not to believe it."""
    solved = solve(rows, names)
    if not solved:
        return None
    weights, spread = solved
    limit = long_limit(runs)
    rng = random.Random(seed)
    whole, drawn = draws(runs, reps, rng, limit)
    floor = Noise.of([same or []], limit)
    noise = Noise.of([same or [], *others], limit)
    # What the switches do not explain is noise too, if the runs are more than the numbers asked of them.
    spare = len(runs) - len(names) - 1
    if spare > 0:
        squares = {}
        for i, metric in enumerate(METRICS):
            y = [r[i] for r in whole]
            found = [sum(a * v for a, v in zip(w, y)) for w in weights]
            squares[metric] = sum((v - found[0] - sum(x * e / 2 for x, e in zip(r, found[1:]))) ** 2 for v, r in zip(y, rows))
        noise = noise.plus(squares, spare) if noise else Noise(squares, spare)
    effects = _weighed(whole, drawn, weights[1:], spread, noise, floor or noise, rng, len(names))
    return {"runs": len(runs), "all": side(whole), "long_over_ms": limit / 1000, "noise_measured": bool(floor),
            "effects": dict(zip(names, effects))}