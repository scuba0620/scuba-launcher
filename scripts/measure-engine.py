# SPDX-License-Identifier: GPL-3.0-or-later
r"""Measures engine builds and switches with nobody at the PC. The steps for the owner: mantenimiento\MEDIR.md.

    python scripts\measure-engine.py --plan check --program base=build\engine\X --runtime <installed version>
    python scripts\measure-engine.py --plan night --name noche1 --program base=build\engine\X --program pgo=build\engine\Y
                                     --runtime <installed version> --cache-from build\pgo\<label>\play\cache
    python scripts\measure-engine.py --resume noche1 [--retry-failed]
    python scripts\measure-engine.py --status noche1 | --stop noche1

Every run starts the engine on copies (program, saves, settings, caches) in build\measure\<name>, waits for the city,
flies the camera route twice (the first pass is thrown away), closes the engine by its own stop file and rests.
A run that crashes, hangs or never gets to the city is tried once more and then marked as failed. One in which shaders
were made or the game was not in front is flown once more too, and if it happens again it counts, with a warning.
Plans:
    check     one run to see that everything works here: watch it.
    same      the first program four times: what changes by itself.
    variants  the programs in balanced order (A B B A ...), after a warm-up run of each that is thrown away.
    mixed     same, and the switches of --switches in a 12-run Plackett-Burman design, in an order (--seed) in which a
              PC that gets slower during the night looks like no switch, and then the winners together against none of
              them, four runs.
    night     same, variants (with two programs or more) and mixed, in that order: a night cut short still says something.
"""
import argparse
import hashlib
import json
import os
import re
import shutil
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from medir import compare, frames, plans, stats  # noqa: E402
from medir.runner import EXE, PICTURES, Runner, Stop  # noqa: E402

MEASURES = REPO / "build" / "measure"
SWITCHES = Path(__file__).resolve().parent / "medir" / "switches-tonight.json"
NAME = re.compile(r"[A-Za-z0-9._-]+")


def fail(text):
    raise SystemExit(f"No se ha empezado: {text}")


def sha256(path):
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def size(folder):
    return sum(p.stat().st_size for p in Path(folder).rglob("*") if p.is_file())


def read_programs(items, runtime):
    """{name: (folder, sha256)} of the programs, refusing what cannot be measured."""
    out = {}
    for item in items:
        name, _, folder = item.partition("=")
        folder = Path(folder)
        if not folder.name or not NAME.fullmatch(name) or name in out:
            fail(f"--program {item}: se escribe nombre=carpeta, con nombres distintos")
        if not (folder / EXE).is_file():
            fail(f"no hay {EXE} en {folder}")
        info = folder / "build-info.json"
        if info.is_file() and str(compare.read_json(info).get("tag", "")).startswith("pgo-train"):
            fail(f"{name} es el motor de entrenar: va lento a propósito y no se mide")
        if not any(d and (Path(d) / "D3D12" / "D3D12Core.dll").is_file() for d in (folder, runtime)):
            fail(f"a {name} le faltan sus DLL (D3D12, dlss...): da con --runtime la carpeta de una versión instalada")
        out[name] = (folder.resolve(), sha256(folder / EXE))
    return out


def make_steps(plan, names, mixed_with, switches, repeats, seed):
    steps = []

    def add(kind, program, on=()):
        steps.append({"id": len(steps) + 1, "plan": kind, "program": program, "on": list(on)})
    if plan == "check":
        add("check", names[0])
        return steps
    kinds = {"night": ["same", "variants", "mixed"], "mixed": ["same", "mixed"]}.get(plan, [plan])
    if plan == "night" and len(names) < 2:
        kinds.remove("variants")
    # The noise is measured with the program it is for: the base, or in the mixed plan alone the one that is mixed.
    first = mixed_with if plan == "mixed" else names[0]
    for name in names if "variants" in kinds else [first]:
        add("warm", name)
    if "same" in kinds:
        for _ in range(4):
            add("same", first)
    if "variants" in kinds:
        for name in plans.balanced(names, repeats):
            add("variants", name)
    if "mixed" in kinds:
        for row in plans.mixed_order(len(switches), seed):
            add("mixed", mixed_with, [s for s, x in zip(switches, row) if x > 0])
    return steps


def prepare(args):
    """Makes the session's folder: copies of everything the engine is going to touch, and the plan."""
    if not args.program:
        fail("falta --program nombre=carpeta")
    programs = read_programs(args.program, args.runtime)
    names = list(programs)
    if args.plan == "variants" and len(names) < 2:
        fail("para comparar versiones hacen falta dos --program")
    if len({sha for _, sha in programs.values()}) < len(names):
        print("Aviso: hay dos programas idénticos en la lista. Vale para medir el ruido, no para comparar.")
    mixed_with = args.mixed_with or names[0]
    if mixed_with not in names:
        fail(f"--mixed-with {mixed_with}: no está en los --program")
    switches = {}
    if args.plan in ("mixed", "night"):
        switches = {s["name"]: str(s["value"]) for s in compare.read_json(args.switches)["switches"]}
        if not 1 <= len(switches) <= 11 or not all(re.fullmatch(r"SCUBA_[A-Z0-9_]+", s) for s in switches):
            fail("la lista de interruptores lleva de 1 a 11 nombres SCUBA_...")
    fixed = {}
    for item in args.set or ():
        key, equals, value = item.partition("=")
        if not equals or not re.fullmatch(r"SCUBA_[A-Z0-9_]+", key) or key in switches or key in fixed:
            fail(f"--set {item}: se escribe SCUBA_NOMBRE=valor, sin repetir ninguno ni los de la lista de interruptores")
        fixed[key] = value
    home = Path(args.player_home)
    game = Path(args.game) if args.game else Path(compare.read_json(home / "launcher" / "config.json")["game_dir"]) / "game_scarlett_master.exe"
    if not game.is_file():
        fail(f"el juego no está en {game}")
    data = home / "data"
    if not data.is_dir():
        fail(f"no hay partidas en {data}: la ruta necesita una partida empezada en la ciudad")
    if args.picture == "player" and not (data / "scuba.toml").is_file():
        print("Aviso: aún no hay scuba.toml en tus datos: --picture player medirá con los ajustes de fábrica del motor.")
    if args.cache_from and not (Path(args.cache_from) / "pipelines").is_dir():
        fail(f"{args.cache_from} no es una carpeta de cachés del motor (no tiene pipelines)")

    name = args.name or f"{args.plan}-{time.strftime('%Y%m%d-%H%M')}"
    if not NAME.fullmatch(name):
        fail("el nombre lleva solo letras, números, punto y guiones")
    folder = MEASURES / name
    if folder.exists():
        fail(f"ya hay una medición {name}: --resume {name} la sigue, o pon otro --name")
    need = sum(size(f) for f, _ in programs.values()) + len(names) * (size(args.runtime) if args.runtime else 0)
    need += 2 * size(data) + (size(args.cache_from) if args.cache_from else 0) + 25 * 2 ** 30
    MEASURES.mkdir(parents=True, exist_ok=True)
    free = shutil.disk_usage(MEASURES).free
    if free < need:
        fail(f"hacen falta {need / 2 ** 30:.0f} GB libres en el disco de {MEASURES} y hay {free / 2 ** 30:.0f}")

    route = plans.join_routes(args.route or sorted(plans.ROUTES.glob("*.route")), 1 if args.plan == "check" else args.passes, 20)
    steps = make_steps(args.plan, names, mixed_with, list(switches), args.repeats, args.seed)
    folder.mkdir()
    try:
        print("Copiando los programas, las partidas y las cachés...", flush=True)
        for n, (source, _) in programs.items():
            to = folder / "programs" / n
            if args.runtime:
                shutil.copytree(args.runtime, to, ignore=shutil.ignore_patterns("mods", "logs", "*.pdb", "build-info.json", EXE))
            shutil.copytree(source, to, dirs_exist_ok=True, ignore=shutil.ignore_patterns("mods", "logs", "*.pdb", "build.log"))
        shutil.copytree(data, folder / "data-original", ignore=shutil.ignore_patterns("*.dmp"))
        if args.cache_from:
            shutil.copytree(args.cache_from, folder / "cache")
        (folder / "cache").mkdir(exist_ok=True)
        (folder / "runs").mkdir()
        (folder / "route.txt").write_text(route, encoding="utf-8")
        plan = {"name": name, "plan": args.plan, "made": time.strftime("%Y-%m-%d %H:%M:%S"), "base": names[0], "picture": args.picture,
                "console": args.console, "game": str(game), "seed": args.seed, "menu_script": args.menu_script and str(Path(args.menu_script).resolve()),
                "programs": {n: {"from": str(f), "sha256": sha} for n, (f, sha) in programs.items()}, "switches": switches, "set": fixed, "steps": steps}
        # Last: a session without its plan was never ready.
        (folder / "plan.json").write_text(json.dumps(plan, indent=1, ensure_ascii=False), encoding="utf-8")
    except BaseException:
        shutil.rmtree(folder, ignore_errors=True)
        raise
    return folder


def show_check(runner):
    """What the check run saw, zone by zone."""
    session = compare.Session(runner.folder)
    run = session.good(runner.plan["steps"][0])
    if not run:
        return False
    _, blocks = frames.read(run["folder"] / "frames.txt")
    print("\nTODO FUNCIONA. Lo que se vio:")
    for z in run["zones"]:
        r = stats.Run(z["name"], frames.cut(blocks, [z]))
        n = stats.side([r.numbers(list(r.blocks), r.long_over(2 * r.median))])
        print(f"  {z['name']:<14} {compare.number(n['avg_fps'])} FPS de media, {compare.number(n['low1_fps'])} en el 1 % bajo")
    print(f"  En la ciudad a los {run.get('start_seconds', 0) / 60:.0f} minutos; la vuelta entera, {run['seconds'] / 60:.0f}.")
    for w in run["warnings"]:
        print(f"  Aviso: {w}")
    print("Si la cámara no atravesó edificios ni se quedó en negro, ya se puede dejar la noche.")
    return True


def session_folder(name):
    folder = MEASURES / name if NAME.fullmatch(name) else Path(name)
    if not (folder / "plan.json").is_file():
        raise SystemExit(f"No hay ninguna medición en {folder}")
    return folder


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--plan", choices=["check", "same", "variants", "mixed", "night"])
    p.add_argument("--name", help="the session's folder in build\\measure")
    p.add_argument("--program", action="append", metavar="NAME=FOLDER", help="a folder with scuba-engine.exe; the first is the base")
    p.add_argument("--runtime", help="an installed version of the engine: its DLL folders go with every program")
    p.add_argument("--cache-from", help="caches to start from (copied), such as those of the training")
    p.add_argument("--switches", default=SWITCHES, help="the switches of the mixed plan")
    p.add_argument("--mixed-with", metavar="NAME", help="the program of the mixed plan (the first)")
    p.add_argument("--picture", choices=list(PICTURES), default="light", help="light: small, so that the processor sets the pace; player: as in scuba.toml")
    p.add_argument("--set", action="append", metavar="SCUBA_NAME=VALUE",
                   help="a variable for every run, over the picture's: SCUBA_CARD_TIMES=1 logs the card's time by shader")
    p.add_argument("--console", choices=["series-x", "series-s"], default="series-x")
    p.add_argument("--repeats", type=int, choices=range(2, 13), default=4, help="runs of each program in variants")
    p.add_argument("--passes", type=int, choices=range(1, 5), default=2, help="flights over the route in a run; the last is measured")
    p.add_argument("--route", action="append", help="route files instead of scripts\\medir\\routes")
    p.add_argument("--menu-script", help="an input script of the engine that gets from the menu to the city")
    p.add_argument("--seed", type=int, default=20)
    p.add_argument("--player-home", default=Path(os.environ.get("LOCALAPPDATA", ".")) / "ScubaPrivate2", help="only read, to copy saves and settings")
    p.add_argument("--game", help="game_scarlett_master.exe, if not where the launcher has it")
    p.add_argument("--resume", metavar="NAME")
    p.add_argument("--retry-failed", action="store_true", help="with --resume: the failed runs too")
    p.add_argument("--status", metavar="NAME")
    p.add_argument("--stop", metavar="NAME", help="stop after the run that is under way")
    args = p.parse_args()
    if sum(map(bool, (args.plan, args.resume, args.status, args.stop))) != 1:
        p.error("one of --plan, --resume, --status or --stop")
    if args.status:
        print((session_folder(args.status) / "progreso.txt").read_text(encoding="utf-8"))
        return 0
    if args.stop:
        (session_folder(args.stop) / "PARAR.txt").write_text("", encoding="utf-8")
        print("Parará al acabar la vuelta de ahora.")
        return 0
    runner = Runner(session_folder(args.resume) if args.resume else prepare(args), say=lambda text: print(text, flush=True))
    name = runner.plan["name"]
    print(f'Medición "{name}", vueltas: {len(runner.plan["steps"])}. Cómo va: {runner.folder / "progreso.txt"}\n'
          "No toques el PC mientras tanto. Para parar: Ctrl+C.", flush=True)
    try:
        runner.session(args.retry_failed)
    except (Stop, KeyboardInterrupt) as e:
        print(f"\nPARADA: {e or 'Ctrl+C'}. Para seguir donde se quedó: python scripts\\measure-engine.py --resume {name}")
        return 3
    if runner.plan["plan"] == "check":
        return 0 if show_check(runner) else 1
    print((runner.folder / "resultado.txt").read_text(encoding="utf-8") if (runner.folder / "resultado.txt").exists() else "Ninguna vuelta buena.")
    return 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    sys.exit(main())
