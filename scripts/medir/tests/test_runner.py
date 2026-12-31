# SPDX-License-Identifier: GPL-3.0-or-later
"""The whole session against a made-up engine (fake_engine.py): no game, no card, no player's folder."""
import json
import os
import sys
import tempfile
import threading
import time
import unittest
from dataclasses import replace
from pathlib import Path

import made_up  # noqa: F401  (the path to medir)
from medir import compare, plans
from medir.runner import Limits, Runner, Stop

QUICK = Limits(start=5, first_start=5, menu=1, stuck=1, frozen=1, after_route=1, front=0.2, close=3, rest=0, cool=0, memory=0.2, busy=0.5, poll=0.02, enter=0.1)
ROUTE = "\n".join(f"zone {z} 0.6\nsettle 0\npoint 0 1 2 3 0 0\npoint 0.6 4 5 6 0 0" for z in (plans.WARM + "1-city", "city"))


class Probe:
    """A PC that is calm unless told."""
    ended, others, temperature, ram, used = (), (), 40.0, 12.0, 500.0

    def __init__(self):
        self.ended, self.enters, self.fronts, self.awake = [], 0, 0, []

    def programs(self, names):
        return [o for o in self.others if o[1] in names]

    def gpu(self):
        return self.temperature, 0.0, self.used

    def free_ram_gb(self):
        return self.ram

    def cpu_busy(self, seconds):
        return 3.0

    def keep_awake(self, on=True):
        self.awake.append(on)

    def press_enter(self, hwnd):
        self.enters += 1

    def to_front(self, hwnd):
        self.fronts += 1

    def end_tree(self, pid):
        self.ended.append(pid)
        os.kill(pid, 9)


class Sessions(unittest.TestCase):
    def setUp(self):
        self.here = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(self.here.cleanup)
        self.folder = Path(self.here.name) / "s"
        for d in ("programs/base", "data-original", "cache", "runs"):
            (self.folder / d).mkdir(parents=True)
        (self.folder / "data-original" / "save.txt").write_text("as it was")
        (self.folder / "route.txt").write_text(ROUTE)
        os.environ.update(FAKE_STARTS=str(self.folder / "starts"), FAKE_SEEN=str(self.folder / "seen"), SCUBA_LEFT_OVER="1", SCUBA_OLD="1")
        self.addCleanup(lambda: [os.environ.pop(k, None) for k in ("FAKE_STARTS", "FAKE_SEEN", "SCUBA_LEFT_OVER", "SCUBA_OLD")])
        self.probe = Probe()

    def runner(self, steps, starts, switches=None, limits=QUICK, new=True):
        if new:
            steps = [{"id": i, "plan": p, "program": "base", "on": list(on)} for i, (p, on) in enumerate(steps, 1)]
            plan = {"name": "s", "plan": "x", "base": "base", "picture": "light", "console": "series-x", "game": "g", "switches": switches or {}, "set": {"SCUBA_FIXED": "1", "SCUBA_NO_MODS": "0"}, "steps": steps}
            (self.folder / "plan.json").write_text(json.dumps(plan))
        (self.folder / "starts").write_text("\n".join(starts))
        engine = Path(__file__).with_name("fake_engine.py")
        return Runner(self.folder, limits, self.probe, lambda *_: [sys.executable, str(engine)], say=lambda _: None)

    def tries(self):
        return [compare.read_json(p) for p in sorted(self.folder.glob("runs/*/run.json"))]

    def test_good_runs_on_copies_with_what_was_asked(self):
        self.assertTrue(self.runner([("same", [])] * 2 + [("mixed", ["SCUBA_A"])], ["good"], {"SCUBA_A": "1"}).session())
        runs = self.tries()
        self.assertEqual([(r["state"], r["closed"], r["exit_code"]) for r in runs], [("good", "bien", 0)] * 3 + [("good", "bien", 0)] * (len(runs) - 3))
        self.assertEqual([z["name"] for z in runs[0]["zones"]], ["calentar-1-city", "city"])
        self.assertAlmostEqual(runs[0]["fps"], 250, delta=3)
        self.assertGreater(self.probe.enters, 0)
        self.assertEqual(self.probe.awake, [True, False])
        self.assertEqual((self.folder / "data-original" / "save.txt").read_text(), "as it was")
        seen = [eval(l) for l in (self.folder / "seen").read_text(encoding="utf-8").splitlines()]
        for name in ("SCUBA_LEFT_OVER", "SCUBA_OLD"):
            self.assertNotIn(name, seen[0])
        self.assertEqual((seen[0]["SCUBA_ENFORCE_PIPELINE"], seen[0]["SCUBA_NO_MODS"], seen[0]["SCUBA_FIXED"], seen[0].get("SCUBA_A"), seen[2]["SCUBA_A"]), ("1", "0", "1", None, "1"))
        for name, value in seen[0].items():
            if ":" in value:
                self.assertTrue(value.startswith(str(self.folder.resolve())), (name, value))
        self.assertIn("RUIDO", (self.folder / "resultado.txt").read_text(encoding="utf-8"))
        self.assertIn("terminada", (self.folder / "progreso.txt").read_text(encoding="utf-8"))

    def test_a_crash_a_hang_and_a_lost_camera_are_tried_again_and_the_rest_goes_on(self):
        self.runner([("same", [])] * 4, ["good", "crash", "good", "hang", "error", "good"]).session()
        runs = self.tries()
        self.assertEqual([(r["step"], r["state"]) for r in runs], [(1, "good"), (2, "failed"), (2, "good"), (3, "failed"), (3, "failed"), (4, "good")])
        self.assertIn("se cerró solo (código 0xc5)", runs[1]["why"])
        self.assertIn("colgado", runs[3]["why"])
        self.assertIn("camera failed to take over", runs[4]["why"])
        text = (self.folder / "resultado.txt").read_text(encoding="utf-8")
        self.assertIn("VUELTAS FALLADAS", text)

    def test_the_other_way_past_the_menu(self):
        self.runner([("same", [])] * 2, ["never"]).session()
        self.assertEqual([(r["step"], r["state"], r["menu"]) for r in self.tries()], [(1, "failed", "enter"), (1, "good", "script"), (2, "good", "script")])
        self.assertIn("no llegó a la ciudad en", self.tries()[0]["why"])

    def test_a_menu_with_a_picture_of_its_own_is_noticed_early(self):
        self.runner([("same", [])], ["menu"]).session()
        first, second = self.tries()
        self.assertIn("se quedó en el menú", first["why"])
        self.assertLess(first["seconds"], 5)
        self.assertEqual((second["state"], second["menu"]), ("good", "script"))
        # No press of A is left for the measured part of the later runs.
        self.assertLess(len((self.folder / "runs" / "002-same-base" / "menu.txt").read_text().splitlines()), 10)

    def test_how_long_the_script_presses(self):
        runner = self.runner([("warm", []), ("same", [])], ["good"])
        def presses(*runs):
            for i, (plan, seconds) in enumerate(runs, 1):
                home = self.folder / "runs" / f"{i:03}-{plan}-base"
                home.mkdir(exist_ok=True)
                (home / "run.json").write_text(json.dumps({"step": i, "plan": plan, "state": "good", "start_seconds": seconds}))
            return runner._menu_script(self.folder, 1500).read_text().splitlines()[-1]
        self.assertEqual(presses(), "1525s press A")
        self.assertEqual(presses(("warm", 2400)), "625s press A")  # the slow first start says nothing of the next ones
        self.assertEqual(presses(("warm", 2400), ("same", 100)), "125s press A")

    def test_nothing_works_so_it_stops(self):
        with self.assertRaises(Stop):
            self.runner([("warm", [])] + [("same", [])] * 5, ["nofile"]).session()
        self.assertEqual(len(self.tries()), 2)
        self.assertIn("SCUBA_FRAME_TIMES", self.tries()[0]["why"])

    def test_an_engine_that_does_not_close_is_ended_and_its_numbers_kept(self):
        self.runner([("same", [])], ["stubborn"]).session()
        run, = self.tries()
        self.assertEqual((run["state"], run["closed"], len(self.probe.ended)), ("good", "por la fuerza", 1))
        self.assertIn("hubo que cerrarlo por la fuerza", run["warnings"])

    def test_shaders_made_in_the_middle_are_flown_again_once(self):
        self.runner([("warm", [])] + [("same", [])] * 3, ["shaders", "shaders", "good", "shaders"]).session()
        runs = self.tries()
        # The warm-up is not measured. The first doubt was put right by flying again; the second was not, and from then
        # on it is only said.
        self.assertEqual([(r["step"], r["state"], r["broke"]) for r in runs],
                         [(1, "good", False), (2, "failed", False), (2, "good", False), (3, "failed", False), (3, "good", False), (4, "good", False)])
        self.assertIn("se hicieron sombreadores durante la medida", runs[1]["why"])
        self.assertEqual([r["shaders_made"] >= 50 for r in runs], [True, True, False, True, True, True])
        for r in runs[4:]:
            self.assertTrue(any("sombreadores" in w for w in r["warnings"]))

    def test_a_game_that_is_not_in_front_is_brought_there_and_flown_again(self):
        self.runner([("same", [])], ["behind", "good"]).session()
        first, second = self.tries()
        self.assertIn("delante solo el 0 %", first["why"])
        self.assertGreater(self.probe.fronts, 0)
        self.assertEqual((first["broke"], second["state"], second["warnings"]), (False, "good", []))

    def test_an_error_while_closing_is_said_and_counts_against_its_switches(self):
        self.runner([("same", [])], ["badend"]).session()
        run, = self.tries()
        self.assertEqual((run["state"], run["exit_code"], run["broke"]), ("good", 3, True))
        self.assertIn("dio un error al cerrarse (código 0x3)", run["warnings"])

    def test_a_game_that_hangs_while_it_loads_does_not_wait_for_the_whole_limit(self):
        self.runner([("same", [])], ["loadhang", "good"], limits=replace(QUICK, start=60, first_start=60)).session()
        first, second = self.tries()
        self.assertIn("colgado al cargar", first["why"])
        self.assertLess(first["seconds"], 10)
        self.assertEqual((first["broke"], second["state"]), (True, "good"))

    def test_a_menu_that_waits_for_shaders_is_not_a_menu_to_get_past(self):
        self.runner([("same", [])], ["held"]).session()
        self.assertEqual([r["state"] for r in self.tries()], ["good"])

    def test_a_mistake_in_the_sums_does_not_end_the_night(self):
        self.addCleanup(setattr, compare, "analyse", compare.analyse)
        compare.analyse = lambda *_: 1 / 0
        self.assertTrue(self.runner([("same", [])] * 2 + [("mixed", ["SCUBA_A"])], ["good"], {"SCUBA_A": "1"}).session())
        self.assertEqual([r["state"] for r in self.tries()], ["good"] * 3)
        self.assertEqual(compare.read_json(self.folder / "plan.json")["confirmed"], [])

    def test_a_busy_card_is_waited_for_and_then_said(self):
        self.probe.used = 4000.0
        self.runner([("same", [])], ["good"], limits=replace(QUICK, busy=60)).session()
        run, = self.tries()
        self.assertTrue(any("ocupa 3.9 GB de la tarjeta: se siguió igual" in w for w in run["warnings"]), run["warnings"])

    def test_an_engine_of_ours_left_open_is_closed_before_a_run(self):
        self.probe.others = [(77, "scuba-engine.exe", str(self.folder.resolve() / "programs" / "base" / "scuba-engine.exe"))]
        self.probe.end_tree = lambda pid: (self.probe.ended.append(pid), setattr(self.probe, "others", []))
        self.runner([("same", [])], ["good"], limits=replace(QUICK, close=0.1)).session()
        self.assertEqual((self.probe.ended, [r["state"] for r in self.tries()]), ([77], ["good"]))

    def test_a_switch_the_engine_did_not_read_is_not_a_measure(self):
        with self.assertRaises(Stop):
            self.runner([("mixed", ["SCUBA_A"])], ["deaf"], {"SCUBA_A": "1"}).session()
        self.assertIn("SCUBA_A", self.tries()[0]["why"])

    def test_stop_and_go_on(self):
        first = self.runner([("same", [])] * 3, ["good"])
        timer = threading.Timer(1.0, lambda: (self.folder / "PARAR.txt").write_text(""))
        timer.start()
        with self.assertRaises(Stop):
            first.session()
        done = len(self.tries())
        self.assertIn(done, (1, 2))
        self.assertTrue(self.runner([], ["good"], new=False).session())
        self.assertEqual([r["step"] for r in self.tries()], [1, 2, 3])

    def test_failed_runs_again_only_when_asked(self):
        self.runner([("same", [])] * 2, ["good", "crash", "crash", "good"]).session()
        self.runner([], ["good"], new=False).session()
        self.assertEqual(len(self.tries()), 3)
        self.runner([], ["good"], new=False).session(retry=True)
        self.assertEqual([(r["step"], r["state"]) for r in self.tries()][-1], (2, "good"))

    def test_the_winners_are_run_once_more(self):
        steps = [("same", [])] * 3 + [("mixed", ["SCUBA_FAST"] if x[0] > 0 else []) for x in plans.plackett_burman(1)]
        self.runner(steps, ["good"], {"SCUBA_FAST": "1"}).session()
        plan = compare.read_json(self.folder / "plan.json")
        self.assertEqual(plan["confirmed"], ["SCUBA_FAST"])
        self.assertEqual([s["on"] for s in plan["steps"][-4:]], [[], ["SCUBA_FAST"], ["SCUBA_FAST"], []])
        self.assertIn("los ganadores contra ninguno: MEJOR", (self.folder / "resultado.txt").read_text(encoding="utf-8"))

    def test_another_game_makes_it_wait_and_then_stop(self):
        self.probe.others = [(4, "scuba-engine.exe", r"C:\somewhere\scuba-engine.exe")]
        with self.assertRaisesRegex(Stop, "otro juego abierto"):
            self.runner([("same", [])], ["good"]).session()
        self.assertEqual((self.tries(), self.probe.ended), ([], []))

    def test_little_memory_is_said(self):
        self.probe.ram = 2.0
        self.runner([("same", [])], ["good"]).session()
        self.assertTrue(any("no estaba tranquilo" in w for w in self.tries()[0]["warnings"]))

    def test_a_pc_that_never_calms_down_does_not_eat_the_night(self):
        self.probe.ram = 2.0
        runner = self.runner([("same", [])], ["good"], limits=replace(QUICK, memory=1.0))
        waited = []
        for ram in (2.0, 2.0, 12.0, 2.0):
            self.probe.ram, began, runner.notes = ram, time.monotonic(), []
            runner.calm()
            waited.append(time.monotonic() - began > 0.9)
        self.assertEqual(waited, [True, False, False, True])

    def test_nothing_outside_the_session_is_removed(self):
        runner = self.runner([("same", [])], ["good"])
        for path in (self.folder, self.folder.parent, "C:\\"):
            self.assertRaises(RuntimeError, runner._remove, path)


if __name__ == "__main__":
    unittest.main()