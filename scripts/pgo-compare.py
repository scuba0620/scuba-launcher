# SPDX-License-Identifier: GPL-3.0-or-later
r"""Says whether one build or switch is faster than another, from the engine's frame time files (SUSPECT_FRAME_TIMES).

    python scripts\pgo-compare.py noche1                      a session of measure-engine.py, by name or folder
    python scripts\pgo-compare.py --a a1.txt a2.txt --b b1.txt b2.txt [--same s1.txt s2.txt s3.txt s4.txt]

Prints a table in Spanish and writes the numbers as JSON: resultado.json and resultado.txt in the session's folder, or
the file of --json. For each comparison: average fps, 1 % and 0.1 % lows, the share of long frames (over twice the
usual one), the difference with its 95 % interval and a verdict. The lows are the mean of the slowest 1 % and 0.1 %.

A file beside a run.json of measure-engine.py counts only its measured part of the route. Any other counts all that is
not start-up, by the time since play began: that is only fair if both were played the same way.
"""
import argparse
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from medir import compare, frames, plans, stats  # noqa: E402

MEASURES = Path(__file__).resolve().parent.parent / "build" / "measure"


def read_run(path):
    path = Path(path)
    _, blocks = frames.read(path)
    beside = path.with_name("run.json")
    if beside.is_file() and (zones := compare.read_json(beside).get("zones")):
        cut = frames.cut(blocks, [z for z in zones if not z["name"].startswith(plans.WARM)])
    else:
        cut = frames.whole(blocks)
    return stats.Run(str(path), cut)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("session", nargs="?")
    p.add_argument("--a", nargs="+", metavar="FILE", help="runs of what there is now")
    p.add_argument("--b", nargs="+", metavar="FILE", help="runs of what is new")
    p.add_argument("--same", nargs="+", metavar="FILE", default=[], help="runs of one program, to learn the noise")
    p.add_argument("--json", help="where the numbers go")
    p.add_argument("--draws", type=int, default=stats.REPS)
    args = p.parse_args()
    if bool(args.session) == bool(args.a and args.b):
        p.error("a session, or --a and --b")
    if args.session:
        folder = MEASURES / args.session if (MEASURES / args.session).is_dir() else Path(args.session)
        if not (folder / "plan.json").is_file():
            raise SystemExit(f"No hay ninguna medición en {folder}")
        session = compare.Session(folder)
        result = compare.analyse(session, args.draws)
        compare.write(session, result)
    else:
        a, b, same = ([read_run(f) for f in files] for files in (args.a, args.b, args.same))
        result = {"name": "archivos", "picture": None, "same": compare.noise_row(same, "--same"), "mixed": None, "confirm": None, "failures": [],
                  "variants": [{"name": "B", "against": "A", **stats.compare(a, b, same, reps=args.draws)}]}
    if args.json:
        Path(args.json).write_text(json.dumps(result, indent=1, ensure_ascii=False), encoding="utf-8")
    print(compare.text(result))


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    main()
