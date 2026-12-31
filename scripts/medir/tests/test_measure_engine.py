# SPDX-License-Identifier: GPL-3.0-or-later
"""What measure-engine.py makes before it starts, on a made-up player's folder, and the lists it comes with."""
import argparse
import contextlib
import importlib.util
import io
import json
import re
import tempfile
import unittest
from pathlib import Path

import made_up  # noqa: F401  (the path to medir)
from medir import compare, plans

SCRIPTS = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("measure_engine", SCRIPTS / "measure-engine.py")
measure = importlib.util.module_from_spec(spec)
spec.loader.exec_module(measure)


class Preparing(unittest.TestCase):
    def setUp(self):
        here = tempfile.TemporaryDirectory()
        self.addCleanup(here.cleanup)
        self.here = Path(here.name)
        self.addCleanup(setattr, measure, "MEASURES", measure.MEASURES)
        measure.MEASURES = self.here / "measure"
        self.file("player/launcher/config.json", json.dumps({"game_dir": str(self.here / "game")}))
        self.file("player/data/scuba.toml", "[meta]\n")
        self.file("player/data/save", "x")
        self.file("game/game_scarlett_master.exe", "x")
        self.file("installed/scuba-engine.exe", "old")
        self.file("installed/D3D12/D3D12Core.dll", "dll")
        self.file("installed/mods/menu.zip", "no")
        self.file("cache/pipelines/drawn-pipelines.txt", "x")
        for name in ("a", "b", "c"):
            self.file(f"{name}/scuba-engine.exe", name)
            self.file(f"{name}/scuba-engine.pdb", "big")
            self.file(f"{name}/build-info.json", json.dumps({"tag": f"pgo-{name}"}))

    def file(self, name, text):
        path = self.here / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def prepare(self, **how):
        how = {"plan": "night", "name": "n", "program": [f"{n}={self.here / n}" for n in "abc"], "runtime": str(self.here / "installed"),
               "cache_from": str(self.here / "cache"), "switches": measure.SWITCHES, "mixed_with": None, "picture": "light", "console": "series-x",
               "repeats": 4, "passes": 2, "route": None, "menu_script": None, "seed": 20, "player_home": self.here / "player", "game": None, "set": None, **how}
        with contextlib.redirect_stdout(io.StringIO()):
            return measure.prepare(argparse.Namespace(**how))

    def test_a_night(self):
        folder = self.prepare()
        plan = compare.read_json(folder / "plan.json")
        self.assertEqual([s["plan"] for s in plan["steps"]], ["warm"] * 3 + ["same"] * 4 + ["variants"] * 12 + ["mixed"] * 12)
        self.assertEqual({p: sum(s["program"] == p for s in plan["steps"] if s["plan"] == "variants") for p in "abc"}, {"a": 4, "b": 4, "c": 4})
        mixed = [s["on"] for s in plan["steps"] if s["plan"] == "mixed"]
        self.assertEqual({n: sum(n in on for on in mixed) for n in plan["switches"]}, dict.fromkeys(plan["switches"], 6))
        self.assertEqual(sorted(p.name for p in (folder / "programs" / "b").iterdir()), ["D3D12", "build-info.json", "scuba-engine.exe"])
        self.assertEqual((folder / "programs" / "b" / "scuba-engine.exe").read_text(), "b")
        self.assertTrue((folder / "data-original" / "save").exists() and (folder / "cache" / "pipelines").is_dir())
        zones = plans.parse_route((folder / "route.txt").read_text(encoding="utf-8"))
        self.assertEqual([z["name"] for z in zones][3:], ["ciudad-dia", "vuelo-rapido", "ciudad-noche"])
        # The same seed gives the same order.
        again = compare.read_json(self.prepare(name="m") / "plan.json")
        self.assertEqual(again["steps"], plan["steps"])

    def test_variables_for_every_run(self):
        folder = self.prepare(plan="check", set=["SCUBA_CARD_TIMES=1", "SCUBA_X=a=b"])
        plan = compare.read_json(folder / "plan.json")
        self.assertEqual(plan["set"], {"SCUBA_CARD_TIMES": "1", "SCUBA_X": "a=b"})
        for wrong in (["PATH=x"], ["SCUBA_X"], ["SCUBA_X=1", "SCUBA_X=2"]):
            with self.assertRaises(SystemExit, msg=str(wrong)):
                self.prepare(name="x", plan="check", set=wrong)

    def test_what_is_refused(self):
        self.prepare()
        for how in ({}, {"name": "x", "program": [f"a={self.here / 'nothing'}"]}, {"name": "x", "runtime": None}, {"name": "x", "plan": "variants", "program": [f"a={self.here / 'a'}"]},
                    {"name": "../x"}, {"name": "x", "cache_from": str(self.here / "game")}, {"name": "x", "mixed_with": "z"}):
            with self.assertRaises(SystemExit, msg=str(how)):
                self.prepare(**how)
        self.file("a/build-info.json", json.dumps({"tag": "pgo-train-x"}))
        with self.assertRaisesRegex(SystemExit, "motor de entrenar"):
            self.prepare(name="x")
        self.assertFalse((measure.MEASURES / "x").exists())


class Lists(unittest.TestCase):
    def test_the_routes(self):
        files = sorted(plans.ROUTES.glob("*.route"))
        zones = plans.parse_route(plans.join_routes(files, 1, 20))
        self.assertTrue(120 <= sum(z["seconds"] for z in zones) <= 180)
        places = {}
        for line in (SCRIPTS.parent / "menu" / "source" / "data" / "locations.txt").read_text(encoding="utf-8").splitlines():
            if not line.startswith("#") and line.count("|") > 4:
                name, x, y = line.split("|")[:3]
                places[name] = float(x), float(y)
        for f in files:
            for line in f.read_text(encoding="utf-8").splitlines():
                if line.startswith("point"):
                    # Every position is a place of the list, by its number.
                    place = re.search(r"# (L\d+) ", line)[1]
                    self.assertEqual(tuple(map(float, line.split()[2:4])), places[place], f"{f.name}: {line}")
        for z in zones:
            self.assertEqual(z["points"][0][0], 0)
            for a, b in zip(z["points"], z["points"][1:]):
                speed = sum((p - q) ** 2 for p, q in zip(a[1:4], b[1:4])) ** 0.5 / (b[0] - a[0])
                self.assertLess(speed, 140, z["name"])  # over 150 m/s the engine gives the city's loader no speed

    def test_the_engine_reads_every_switch_of_the_list(self):
        """A name the engine no longer reads would be measured against itself. (The lines move; the names must not.)"""
        listed = compare.read_json(measure.SWITCHES)
        self.assertEqual(len(listed["switches"]), 10)
        names = [s["name"] for part in ("switches", "another_night", "left_out") for s in listed[part]]
        self.assertEqual(len(names), len(set(names)))
        for s in listed["switches"] + listed["another_night"] + listed["left_out"]:
            source = (SCRIPTS.parent / "engine" / s["source"].rsplit(":", 1)[0]).read_text(encoding="utf-8")
            self.assertIn(f'"{s["name"]}"', source)

if __name__ == "__main__":
    unittest.main()