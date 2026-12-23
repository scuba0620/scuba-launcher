# SPDX-License-Identifier: GPL-3.0-or-later
"""From the runs of a measuring session to its result: numbers for JSON, and tables in Spanish for the owner."""
import json
import math
from pathlib import Path

from . import frames, plans, stats

SAID = {stats.BETTER: "mejor", stats.WORSE: "peor", stats.SAME: "no se ve diferencia"}
ROWS = (("avg", "media", "avg_fps", " FPS", " %"), ("low1", "1 % bajo", "low1_fps", " FPS", " %"),
        ("low01", "0,1 % bajo", "low01_fps", " FPS", " %"), ("long", "largos", "long_percent", " %", " puntos"))


def read_json(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


class Session:
    """The folder measure-engine.py works in: plan.json and one folder per run with its run.json."""

    def __init__(self, folder):
        self.folder = Path(folder)
        self.plan = read_json(self.folder / "plan.json")
        # Every try of every step, in order.
        self.tries = {}
        for path in sorted(self.folder.glob("runs/*/run.json")):
            run = read_json(path)
            run["folder"] = path.parent
            self.tries.setdefault(run["step"], []).append(run)

    def good(self, step):
        return next((r for r in self.tries.get(step["id"], []) if r["state"] == "good"), None)

    def steps(self, plan):
        return [s for s in self.plan["steps"] if s["plan"] == plan]

    def frames(self, step):
        """The measured frames of a step's good run, or None."""
        run = self.good(step)
        if not run:
            return None
        zones = [z for z in run["zones"] if not z["name"].startswith(plans.WARM)]
        _, blocks = frames.read(run["folder"] / "frames.txt")
        return stats.Run(run["folder"].name, frames.cut(blocks, zones))

    def runs(self, plan):
        return [(s, r) for s in self.steps(plan) if (r := self.frames(s))]


def failures(session):
    """What failed, and for each switch how many runs broke with it on and with it off."""
    lost, tried = [], {}
    for s in session.plan["steps"]:
        for r in session.tries.get(s["id"], []):
            if r["state"] == "failed":
                lost.append({"run": r["folder"].name, "plan": s["plan"], "program": s["program"], "on": s["on"],
                             "why": r["why"], "made_up": bool(session.good(s))})
        if s["plan"] == "mixed":
            broke = any(r.get("broke", r["state"] == "failed") for r in session.tries.get(s["id"], []))
            for name in session.plan["switches"]:
                row = tried.setdefault(name, {"on": 0, "off": 0})
                row["on" if name in s["on"] else "off"] += broke
    return lost, tried


def noise_row(runs, program):
    """What runs of the same program show, or None with fewer than two."""
    if len(runs) < 2:
        return None
    limit = stats.long_limit(runs)
    noise = stats.Noise.of([runs], limit)
    whole, _ = stats.draws(runs, 0, None, limit)
    return {"program": program, **stats.side(whole), "each_fps": [math.exp(w[0]) for w in whole],
            "deviation_percent": stats.percent("avg", noise.sd["avg"]),
            "least_believed": {f"{n} and {n}": stats.percent("avg", noise.least("avg", (2 / n) ** 0.5)) for n in (2, 4)}}


def analyse(session, reps=stats.REPS):
    """Everything the session's good runs say. Plans that are not finished give what there is."""
    out = {"name": session.plan["name"], "picture": session.plan["picture"], "same": None, "variants": [], "mixed": None, "confirm": None}
    out["failures"], broke = failures(session)
    same = [r for _, r in session.runs("same")]
    variants = {}
    for s, r in session.runs("variants"):
        variants.setdefault(s["program"], []).append(r)
    confirm = {}
    for s, r in session.runs("confirm"):
        confirm.setdefault(bool(s["on"]), []).append(r)

    out["same"] = noise_row(same, next((s["program"] for s in session.steps("same")), session.plan["base"]))
    base = variants.pop(session.plan["base"], [])
    if base:
        for name, runs in variants.items():
            others = [g for n, g in variants.items() if n != name]
            out["variants"].append({"name": name, "against": session.plan["base"], **stats.compare(base, runs, same, others, reps)})
    groups = [g for g in [base, *variants.values(), *confirm.values()] if len(g) > 1]
    mixed = session.runs("mixed")
    if mixed:
        names = list(session.plan["switches"])
        rows = [[1.0 if n in s["on"] else -1.0 for n in names] for s, _ in mixed]
        found = stats.mixed([r for _, r in mixed], rows, names, same, groups, reps)
        # A switch that only breaks when it is on is out, whatever its speed.
        suspects = [n for n in names if broke[n]["on"] > broke[n]["off"] + 1]
        out["mixed"] = {"runs": len(mixed), "of": len(session.steps("mixed")), "enough": bool(found), **(found or {}), "broke": broke, "suspects": suspects}
        for n, e in ((found or {}).get("effects") or {}).items():
            e["suspect"] = n in suspects
    if len(confirm) == 2:
        step = next(s for s in session.steps("confirm") if s["on"])
        out["confirm"] = {"on": step["on"], **stats.compare(confirm[False], confirm[True], same, [g for g in groups if g not in confirm.values()], reps)}
    return out


def winners(result):
    """The switches worth four more runs: better on their own interval in the average or in the slow frames, worse in
    neither, not broken. It is only to try them again: what is said of them comes from those runs."""
    effects = (result["mixed"] or {}).get("effects") or {}
    return [n for n, e in effects.items() if not e["suspect"] and max(e["avg"]["low_alone"], e["low1"]["low_alone"]) > 0
            and stats.WORSE not in (e["avg"]["verdict"], e["low1"]["verdict"])]


# ---- Spanish ----

def number(v, places=1, sign=False):
    v = round(v, places) or 0.0  # no "-0,0"
    return f"{v:{'+' if sign and v else ''}.{places}f}".replace(".", ",").replace("-", "−")


def _believed(m, unit):
    return "sin ruido medido" if m["least_believed"] is None else f"se cree desde {number(m['least_believed'], 1 if unit == ' %' else 2)}"


def _table(c, a, b):
    out = [f"  {b} contra {a}: {SAID[c['verdict']].upper()}"]
    for metric, title, key, unit, change in ROWS:
        m = c["metrics"][metric]
        d = 1 if change == " %" else 2
        out.append(f"    {title:<11}{number(c['a'][key], d):>7} → {number(c['b'][key], d):>6}{unit:<5}"
                   f"{number(m['difference'], d, True) + change:>14}  (entre {number(m['low'], d, True)} y {number(m['high'], d, True)}; "
                   f"{_believed(m, change)})  {SAID[m['verdict']]}")
    return out


def text(result):
    out = [f'RESULTADO DE "{result["name"]}"', ""]
    s = result["same"]
    if s:
        out += [f"RUIDO: el mismo programa ({s['program']}) {s['runs']} veces",
                f"  Vueltas: {'  '.join(number(v) for v in s['each_fps'])} FPS",
                f"  De una vuelta a otra cambia un {number(s['deviation_percent'], 2)} %. Con 4 vueltas por lado no se cree nada menor "
                f"de un {number(s['least_believed']['4 and 4'], 1)} %; con 2, de un {number(s['least_believed']['2 and 2'], 1)} %.", ""]
    else:
        out += ["RUIDO: sin medir (plan same). Lo de abajo solo se compara con lo que cambian sus propias vueltas.", ""]
    if result["variants"]:
        out.append("VERSIONES DEL PROGRAMA")
        for c in result["variants"]:
            out += _table(c, c["against"], c["name"])
        out.append("")
    m = result["mixed"]
    if m:
        out.append(f"INTERRUPTORES: {m['runs']} de {m['of']} vueltas mezcladas")
        if not m["enough"]:
            out.append("  Faltan vueltas para poder separarlos. Repite las falladas: --resume NOMBRE --retry-failed")
            if m["suspects"]:
                out.append(f"  El juego falla con esto puesto, quítalo de la lista: {', '.join(m['suspects'])}")
        else:
            wide = max(map(len, m["effects"]))
            out.append(f"  {'':<{wide}}  {'media':>8}  {'(entre)':<17} {'1 % bajo':>8} {'0,1 % bajo':>10}  veredicto")
            for n, e in sorted(m["effects"].items(), key=lambda i: -i[1]["avg"]["difference"]):
                a, l, worst = e["avg"], e["low1"], e["low01"]
                said = SAID[a["verdict"]]
                if stats.WORSE in (l["verdict"], worst["verdict"]):
                    said += ", peor en los tirones"
                elif stats.BETTER in (l["verdict"], worst["verdict"]):
                    said += ", mejor en los tirones"
                if e["suspect"]:
                    said = "FALLA: no usar"
                span = f"({number(a['low'], 1, True)} a {number(a['high'], 1, True)})"
                out.append(f"  {n:<{wide}}  {number(a['difference'], 1, True) + ' %':>8}  {span:<17} {number(l['difference'], 1, True) + ' %':>8} "
                           f"{number(worst['difference'], 1, True) + ' %':>10}  {said}")
            least = next(iter(m["effects"].values()))["avg"]["least_believed"]
            out.append(f"  Los márgenes ya cuentan que se miran {len(m['effects'])} a la vez." + ("" if least is None else f" Se cree desde un {number(least)} %."))
        out.append("")
    c = result["confirm"]
    if c:
        out += ["LOS GANADORES JUNTOS, contra ninguno", f"  Puestos: {', '.join(c['on'])}"] + _table(c, "ninguno", "los ganadores") + [""]
    if result["failures"]:
        out.append("VUELTAS FALLADAS")
        for f in result["failures"]:
            on = f" Puestos: {', '.join(f['on'])}." if f["on"] else ""
            out.append(f"  {f['run']}: {f['why']}.{' Repetida y bien.' if f['made_up'] else ''}{on}")
        out.append("")
    if len(out) <= 4 and not s:
        out.append("Todavía no hay vueltas buenas que comparar.")
    if any(c["metrics"]["low1"]["verdict"] == stats.WORSE for c in result["variants"] + ([c] if c else [])):
        out.append("Ojo: algo de lo de arriba gana en la media pero va peor en el 1 % bajo (más tirones). Eso se nota jugando.")
    out.append('"Mejor" y "peor" solo se dicen cuando el margen entero queda a un lado del cero y la diferencia pasa del ruido.')
    return "\n".join(out) + "\n"


def write(session, result):
    (session.folder / "resultado.json").write_text(json.dumps(result, indent=1, ensure_ascii=False), encoding="utf-8")
    (session.folder / "resultado.txt").write_text(text(result), encoding="utf-8")
