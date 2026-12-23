# SPDX-License-Identifier: GPL-3.0-or-later
"""python -m unittest discover -s scripts\\medir\\tests -t scripts\\medir\\tests"""
import json
import math
import random
import tempfile
import unittest
from pathlib import Path

import made_up
from medir import compare, frames, plans, stats

REPS = 300


def write_run(folder, step, number, zones=None, state="good", gain=0.0, seed=0, why=""):
    """A run folder as measure-engine.py leaves it, with a frame time file in the engine's format."""
    home = folder / "runs" / f"{number:02}-{step['plan']}-{step['program']}"
    home.mkdir(parents=True)
    start, spans, lines = 1_766_000_000_000, [], ["# settings SUSPECT_NO_MODS=1"]
    if state == "good":
        at = float(start)
        # What is before the route must not count: slow frames of the loading.
        lines += [f"# 0.0 startup=1 made_in_play=0 unix_ms={start}", *["90000"] * 50]
        blocks = made_up.frames(random.Random(seed), gain=gain)
        for prefix in (plans.WARM + "1-", ""):
            for zone, count in made_up.ZONES:
                begin = at
                for k in range(count):
                    times = [us * 3 for us in blocks[zone, k]] if prefix else blocks[zone, k]
                    at += sum(times) / 1000
                    lines += [f"# {(at - start) / 1000:.1f} startup=0 made_in_play=2 unix_ms={round(at)}", *map(str, times)]
                spans.append({"name": prefix + zone, "start_ms": begin, "end_ms": at, "seconds": (at - begin) / 1000})
    (home / "frames.txt").write_text("\n".join(lines) + "\n12", encoding="utf-8")
    (home / "run.json").write_text(json.dumps({"step": step["id"], "state": state, "why": why, "zones": spans}), encoding="utf-8")


def make_session(folder, steps, switches=()):
    plan = {"name": "prueba", "picture": "light", "base": "base", "switches": {s: "1" for s in switches}, "steps": steps}
    (folder / "plan.json").write_text(json.dumps(plan), encoding="utf-8")


class Comparing(unittest.TestCase):
    def verdicts(self, gain, seed):
        rng = random.Random(seed)
        same, a, b = made_up.runs(rng, 4), made_up.runs(rng, 4), made_up.runs(rng, 4, gain=gain)
        return stats.compare(a, b, same, reps=REPS)

    def test_equal_programs_show_no_difference(self):
        for seed in range(8):
            result = self.verdicts(0.0, seed)
            for metric in ("avg", "low1", "low01"):
                self.assertEqual(result["metrics"][metric]["verdict"], stats.SAME, (seed, metric))

    def test_two_per_cent_is_found_in_the_noise(self):
        found = [self.verdicts(0.02, seed) for seed in range(8)]
        self.assertGreaterEqual(sum(r["verdict"] == stats.BETTER for r in found), 7)
        self.assertTrue(all(r["metrics"]["avg"]["low"] < 2 < r["metrics"]["avg"]["high"] for r in found))

    def test_two_per_cent_less_is_worse(self):
        self.assertEqual(self.verdicts(-0.02, 1)["verdict"], stats.WORSE)

    def test_nothing_smaller_than_the_measured_noise_is_believed(self):
        rng = random.Random(5)
        shaky = made_up.runs(rng, 4, run_noise=0.03)
        a, b = made_up.runs(rng, 4, run_noise=0.0005), made_up.runs(rng, 4, run_noise=0.0005, gain=0.02)
        avg = stats.compare(a, b, shaky, reps=REPS)["metrics"]["avg"]
        self.assertGreater(avg["least_believed"], avg["difference"])
        self.assertEqual(avg["verdict"], stats.SAME)

    def test_one_run_a_side_and_no_noise_decides_nothing(self):
        rng = random.Random(6)
        result = stats.compare([made_up.run(rng)], [made_up.run(rng, gain=0.2)], reps=REPS)
        self.assertFalse(result["noise_measured"])
        self.assertEqual(result["verdict"], stats.SAME)

    def test_blocks_without_slow_frames_still_give_the_slowest_ones(self):
        # The slow frames are all in one block, and a draw of the blocks may leave it out.
        blocks = {("z", k): [10_000] * 300 for k in range(9)} | {("z", 9): [20_000] * 300}
        run = stats.Run("run", blocks)
        fast = [("z", 0)] * 10
        self.assertEqual([round(math.exp(v)) for v in run.numbers(fast, run.long_over(15_000))[:3]], [100, 100, 100])
        both = [("z", 0)] * 9 + [("z", 9)]
        self.assertEqual([round(math.exp(v)) for v in run.numbers(both, run.long_over(15_000))[:3]], [91, 50, 50])

    def test_students_t(self):
        for p, dof, expected in ((0.975, 1, 12.7062), (0.975, 3, 3.1824), (0.975, 10, 2.2281), (0.995, 5, 4.0321)):
            self.assertAlmostEqual(stats.t_quantile(p, dof), expected, 3)


class Mixing(unittest.TestCase):
    def test_any_two_switches_meet_all_four_ways_three_times(self):
        rows = plans.plackett_burman(11)
        for i in range(11):
            self.assertEqual(sum(r[i] for r in rows), 0)
            for j in range(i):
                self.assertEqual(sorted((r[i], r[j]) for r in rows), sorted([(-1, -1), (-1, 1), (1, -1), (1, 1)] * 3))

    def test_a_pc_that_drifts_during_the_night_looks_like_no_switch(self):
        def with_the_clock(rows, count):
            times = [i - 5.5 for i in range(12)]
            return max(abs(sum(t * r[j] for t, r in zip(times, rows))) / math.sqrt(12 * sum(t * t for t in times)) for j in range(count))
        for count, most in ((1, 0.05), (9, 0.25), (10, 0.25), (11, 0.4)):
            rows = plans.mixed_order(count, 20)
            self.assertEqual(sorted(rows), sorted(plans.plackett_burman(count)))
            self.assertLess(with_the_clock(rows, count), most)
        self.assertEqual(plans.mixed_order(10, 3), plans.mixed_order(10, 3))
        names, rng = [f"S{i}" for i in range(10)], random.Random(14)
        rows = plans.mixed_order(10, 20)
        runs = [made_up.run(rng, gain=-0.03 * i / 11) for i in range(12)]
        effects = stats.mixed(runs, rows, names, made_up.runs(rng, 4), reps=REPS)["effects"]
        self.assertEqual({e["avg"]["verdict"] for e in effects.values()}, {stats.SAME})

    def test_one_bad_switch_among_ten_good_ones(self):
        rng = random.Random(11)
        names = [f"S{i}" for i in range(11)]
        rows = plans.plackett_burman(11)
        runs = [made_up.run(rng, gain=sum(0.004 for i, x in enumerate(r) if i != 4 and x > 0) - 0.05 * (r[4] > 0)) for r in rows]
        effects = stats.mixed(runs, rows, names, made_up.runs(rng, 4), reps=1000)["effects"]
        self.assertEqual([n for n in names if effects[n]["avg"]["verdict"] == stats.WORSE], ["S4"])
        self.assertAlmostEqual(effects["S4"]["avg"]["difference"], -5, delta=1.2)

    def test_a_lost_run_leaves_the_rest_usable_and_two_lost_do_not(self):
        rng = random.Random(12)
        names, rows = [f"S{i}" for i in range(10)], plans.plackett_burman(10)
        runs = [made_up.run(rng, gain=0.05 * (r[2] > 0)) for r in rows]
        same = made_up.runs(rng, 4)
        for lost in range(12):
            solved = stats.solve([r for i, r in enumerate(rows) if i != lost], names)
            self.assertIsNotNone(solved, lost)
        effects = stats.mixed(runs[1:], rows[1:], names, same, reps=REPS)["effects"]
        self.assertEqual(effects["S2"]["avg"]["verdict"], stats.BETTER)
        self.assertIsNone(stats.mixed(runs[2:], rows[2:], names, same, reps=REPS))

    def test_order_there_and_back(self):
        self.assertEqual("".join(plans.balanced(list("AB"), 4)), "ABBABAAB")
        order = plans.balanced(list("ABC"), 4)
        self.assertEqual({n: sum(i for i, m in enumerate(order) if m == n) for n in "ABC"}, {"A": 22, "B": 22, "C": 22})


class Files(unittest.TestCase):
    def test_a_torn_last_line_is_left_out_and_rubbish_is_refused(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "f.txt"
            path.write_text("# settings A=1 B=2\n# 5.0 startup=1 made_in_play=0 unix_ms=5000\n16000\n17000\n1", encoding="utf-8")
            settings, blocks = frames.read(path)
            self.assertEqual((settings, blocks[0].times, blocks[0].startup), ("A=1 B=2", [16000, 17000], True))
            path.write_text("# 5.0 startup=1 made_in_play=0 unix_ms=5000\nhola\n", encoding="utf-8")
            self.assertRaises(ValueError, frames.read, path)

    def test_the_shaders_made_in_the_measured_zones_and_no_others(self):
        blocks = [frames.Block(False, made, 5000 * (i + 1), [16_000]) for i, made in enumerate((3, 40, 41, 90, 95))]
        zone = lambda start, end: {"name": "z", "start_ms": start, "end_ms": end, "seconds": 5}  # noqa: E731
        self.assertEqual(frames.made(blocks, [zone(10_100, 14_900)]), 1)
        self.assertEqual(frames.made(blocks, [zone(10_100, 14_900), zone(21_000, 24_000)]), 6)
        self.assertEqual(frames.made(blocks, [zone(24_000, 31_000)]), 5)  # the file ends before the zone

    def test_frames_go_to_the_stretch_of_the_route_they_end_in(self):
        blocks = [frames.Block(False, 0, 10_000, [1_000_000] * 10), frames.Block(False, 0, 20_000, [2_000_000] * 5)]
        zones = [{"name": "z", "start_ms": 2000, "end_ms": 17000, "seconds": 15}]
        got = frames.cut(blocks, zones)
        self.assertEqual([len(got["z", k]) for k in range(3)], [4, 4, 3])
        self.assertEqual(sum(sum(v) for v in got.values()), 14_000_000)


class Sessions(unittest.TestCase):
    def test_a_whole_night_with_a_crashed_run(self):
        switches = [f"SUSPECT_S{i}" for i in range(10)]
        steps, runs = [], []

        def add(plan, program="base", on=(), **how):
            steps.append({"id": len(steps) + 1, "plan": plan, "program": program, "on": list(on)})
            runs.append(how)
        add("warm", gain=-0.3)
        for i in range(4):
            add("same", seed=100 + i)
        for i, name in enumerate(plans.balanced(["base", "pgo"], 4)):
            add("variants", name, seed=200 + i, gain=0.04 * (name == "pgo"))
        for i, row in enumerate(plans.plackett_burman(10)):
            on = [s for s, x in zip(switches, row) if x > 0]
            add("mixed", on=on, seed=300 + i, gain=0.03 * (switches[1] in on) - 0.03 * (switches[7] in on))
        with tempfile.TemporaryDirectory() as d:
            folder = Path(d)
            crashed = steps[-3]
            for n, (step, how) in enumerate(zip(steps, runs), 1):
                if step is crashed:
                    write_run(folder, step, n, state="failed", why="se cerró sola (código 3221225477)")
                else:
                    write_run(folder, step, n, **how)
            make_session(folder, steps, switches)
            session = compare.Session(folder)
            result = compare.analyse(session, REPS)
            text = compare.text(result)
            compare.write(session, result)
            self.assertEqual(json.loads((folder / "resultado.json").read_text(encoding="utf-8"))["name"], "prueba")
        self.assertEqual(result["same"]["runs"], 4)
        # The first pass of the route is three times slower: it is not in the numbers.
        self.assertGreater(result["same"]["avg_fps"], 45)
        self.assertEqual([(v["name"], v["verdict"]) for v in result["variants"]], [("pgo", stats.BETTER)])
        self.assertEqual((result["mixed"]["runs"], result["mixed"]["enough"]), (11, True))
        effects = result["mixed"]["effects"]
        self.assertEqual(effects[switches[1]]["avg"]["verdict"], stats.BETTER)
        self.assertEqual(effects[switches[7]]["avg"]["verdict"], stats.WORSE)
        self.assertIn(switches[1], compare.winners(result))
        self.assertNotIn(switches[7], compare.winners(result))
        self.assertEqual(len(result["failures"]), 1)
        for word in ("pgo contra base: MEJOR", "11 de 12 vueltas mezcladas", "código 3221225477", "RUIDO"):
            self.assertIn(word, text)

    def test_a_switch_that_breaks_the_game_is_never_a_winner(self):
        switches = [f"SUSPECT_S{i}" for i in range(10)]
        with tempfile.TemporaryDirectory() as d:
            folder, steps, n = Path(d), [], 0
            for i, row in enumerate(plans.plackett_burman(10)):
                on = [s for s, x in zip(switches, row) if x > 0]
                step = {"id": i + 1, "plan": "mixed", "program": "base", "on": on}
                steps.append(step)
                # It broke at the first try in three of its runs, and the second try was good and fast.
                if switches[0] in on and sum(switches[0] in s["on"] for s in steps) <= 3:
                    n += 1
                    write_run(folder, step, n, state="failed", why="colgada")
                n += 1
                write_run(folder, step, n, seed=i, gain=0.2 * (switches[0] in on))
            make_session(folder, steps, switches)
            result = compare.analyse(compare.Session(folder), REPS)
        self.assertTrue(result["mixed"]["effects"][switches[0]]["suspect"])
        self.assertEqual(compare.winners(result), [])
        self.assertIn("FALLA: no usar", compare.text(result))

    def test_a_switch_that_never_runs_is_named_though_the_rest_cannot_be_told_apart(self):
        switches = [f"SUSPECT_S{i}" for i in range(10)]
        with tempfile.TemporaryDirectory() as d:
            folder, steps = Path(d), []
            for i, row in enumerate(plans.plackett_burman(10)):
                on = [s for s, x in zip(switches, row) if x > 0]
                steps.append({"id": i + 1, "plan": "mixed", "program": "base", "on": on})
                bad = switches[3] in on
                write_run(folder, steps[-1], i, seed=i, state="failed" if bad else "good", why="se cerró solo" if bad else "")
            make_session(folder, steps, switches)
            result = compare.analyse(compare.Session(folder), REPS)
        self.assertEqual((result["mixed"]["enough"], result["mixed"]["suspects"]), (False, [switches[3]]))
        self.assertIn("El juego falla con esto puesto, quítalo de la lista: SUSPECT_S3", compare.text(result))

    def test_nothing_measured_yet(self):
        with tempfile.TemporaryDirectory() as d:
            make_session(Path(d), [{"id": 1, "plan": "same", "program": "base", "on": []}])
            result = compare.analyse(compare.Session(d), REPS)
        self.assertIn("Todavía no hay vueltas buenas", compare.text(result))


if __name__ == "__main__":
    unittest.main()
