# SPDX-License-Identifier: GPL-3.0-or-later
"""Runs a measuring plan with nobody at the PC: starts the engine on copies, flies the route, closes it, goes on."""
import json
import msvcrt
import os
import re
import shutil
import stat
import subprocess
import sys
import threading
import time
from dataclasses import dataclass
from pathlib import Path

from . import compare, frames, plans, windows

EXE = "scuba-engine.exe"
GAMES = {EXE, "scuba.exe"}

# Every run: no mods, no dialogs, nobody's keys, no generated frames, no cap, always the same weather rules.
# SCUBA_BENCH_LOCK_PHYSICAL_INPUT turns the engine's bench mode on, which skips most of scuba.toml:
# SCUBA_ENFORCE_PIPELINE puts it back (engine\apps\scuba\src\run.rs, should_enforce_pipeline).
ALWAYS = {
    "SCUBA_BENCH_LOCK_PHYSICAL_INPUT": "1", "SCUBA_ENFORCE_PIPELINE": "1", "SCUBA_NO_MODS": "1", "SCUBA_NO_ADVISOR": "1",
    "SCUBA_SKIP_INTRO": "1", "SCUBA_ACHIEVEMENTS": "0", "SCUBA_WEATHER": "off", "SCUBA_FRAME_GENERATION": "off",
    "SCUBA_XESS_FG": "off", "SCUBA_FRAME_WARP": "off", "SCUBA_MFG_UNLOCKER": "0", "SCUBA_VSYNC": "0",
    "SCUBA_SYNC_INTERVAL": "0", "SCUBA_FRAME_RATE": "240", "SCUBA_FRAME_PACING": "cap", "SCUBA_UNFOCUSED_FPS": "0",
    "SCUBA_HDR": "0",
}
PICTURES = {
    # A small picture leaves the card idle, so the processor sets the pace: what builds and switches change is seen.
    "light": {"SCUBA_RESOLUTION": "1280x720", "SCUBA_UPSCALER": "dlss", "SCUBA_UPSCALER_SCALE": "ultra performance",
              "SCUBA_REFLEX": "off"},
    # As the player has it in scuba.toml.
    "player": {},
}
# The plans as the owner reads them.
CALLED = {"check": "prueba", "warm": "calentar", "same": "ruido", "variants": "versiones", "mixed": "interruptores", "confirm": "ganadores"}
OURS = re.compile(r"^SCUBA_", re.I)


@dataclass
class Limits:
    """Seconds, except where said."""
    start: float = 1500        # to be in the world
    first_start: float = 5400  # the same for a warm-up run, which may have to make every pipeline
    menu: float = 240          # with a 3D picture that is not the city, and no shader being made: a menu that Enter does not get past
    stuck: float = 150         # without a new frame, once in the world
    frozen: float = 600        # the same while it loads
    after_route: float = 20    # for the engine to write the last frames of the route
    close: float = 180         # it writes its shader cache then, and one cut short would make the next run start cold
    rest: float = 45           # between runs, at least
    cool: float = 300          # for the card to cool down, at most
    memory: float = 600        # for memory and processor to calm down, at most: then it goes on and says so
    busy: float = 3600         # for another game to close, at most: then the session stops, and can be resumed
    free_ram_gb: float = 7
    poll: float = 0.25
    enter: float = 4           # between presses of Enter at the game's menu
    front: float = 10          # between tries to put the game in front before the part that is measured
    shaders: int = 20          # pipelines made in the measured part: with more, the run is flown again
    failed_in_a_row: int = 6   # runs


class Stop(Exception):
    """The session stops here and can be resumed."""


class Log:
    """The engine's messages, read as they come: each line's clock is what ties the route to the frame times."""
    START = re.compile(r"bench_route: zone \d+ '([^']*)' start")
    END = re.compile(r"bench_route: zone \d+ '([^']*)' end: (\d+) frames")

    def __init__(self, stream, path):
        self.zones, self.error, self.world_at, self.finished = [], None, None, False
        self.thread = threading.Thread(target=self._read, args=(stream, path), daemon=True)
        self.thread.start()

    def _read(self, stream, path):
        with stream, open(path, "w", encoding="utf-8") as out:
            for raw in stream:
                now = time.time() * 1000
                line = raw.decode("utf-8", "replace").rstrip()
                out.write(f"{now:.0f} {line}\n")
                if "bench_route: " not in line:
                    continue
                out.flush()
                if m := self.START.search(line):
                    self.zones.append({"name": m[1], "start_ms": now, "end_ms": None})
                elif (m := self.END.search(line)) and self.zones and self.zones[-1]["name"] == m[1]:
                    self.zones[-1].update(end_ms=now, frames=int(m[2]))
                elif "bench_route: ERROR: " in line:
                    self.error = line.split("bench_route: ERROR: ", 1)[1]
                elif "bench_route: world shown" in line:
                    self.world_at = time.monotonic()
                elif "bench_route: finished" in line:
                    self.finished = True


class Runner:
    def __init__(self, folder, limits=None, probe=windows, command=None, say=print):
        self.folder = Path(folder).resolve()
        self.limits = limits or Limits()
        self.probe = probe
        self.command = command or self._command
        self.say = say
        self.plan = compare.read_json(self.folder / "plan.json")
        self.stop_file = self.folder / "stop"
        self.park_file = self.folder / "PARAR.txt"
        self.notes = []
        self.restless = False  # the last wait for the PC to calm down was in vain

    # ---- Files: only inside the session's folder ----

    def _own(self, path):
        path = Path(path).resolve()
        if self.folder not in path.parents:
            raise RuntimeError(f"{path} is outside {self.folder}")
        return path

    def _remove(self, path):
        def writable(function, name, _):
            os.chmod(name, stat.S_IWRITE)
            function(name)
        if (path := self._own(path)).is_dir():
            shutil.rmtree(path, **{"onexc" if sys.version_info >= (3, 12) else "onerror": writable})

    def _fresh_data(self):
        """Saves and settings as they were at the start of the session, for every run."""
        data = self._own(self.folder / "data")
        self._remove(data)
        shutil.copytree(self.folder / "data-original", data)
        toml = data / "scuba.toml"
        if not toml.exists():  # the engine fills in its defaults only from a file that exists
            toml.write_text(f'[meta]\nconsole = "{self.plan["console"]}"\n', encoding="utf-8")
        return data

    # ---- One run ----

    def _command(self, step, home, data):
        program = self.folder / "programs" / step["program"] / EXE
        return [str(program), "run", self.plan["game"], "--execute", "--console", self.plan["console"], "--config",
                str(data / "scuba.toml"), "--progress-file", str(home / "progress.json"), "--"]

    def environment(self, step, home, data, page, script):
        env = {k: v for k, v in os.environ.items() if not OURS.match(k)}
        env.update(ALWAYS, **PICTURES[self.plan["picture"]])
        env.update(self.plan.get("set", {}))
        env.update({
            "SCUBA_DATA_DIR": str(data), "SCUBA_CACHE_DIR": str(self.folder / "cache"),
            # The player's settings.ini may name a folder of its own for these.
            "SCUBA_PIPELINE_CACHE_DIR": str(self.folder / "cache" / "pipelines"),
            "SCUBA_BENCH_ROUTE": str(self.folder / "route.txt"), "SCUBA_FRAME_TIMES": str(home / "frames.txt"),
            "SCUBA_PGO_STOP_FILE": str(self.stop_file), "SCUBA_QA_REMOTE": page,
        })
        if script:
            env["SCUBA_INPUT_SCRIPT"] = str(script)
        env.update({name: self.plan["switches"][name] for name in step["on"]})
        return env

    def _menu_script(self, home, limit):
        """The other way past the menu: the pad's A every 5 s, by the engine's own input script, for as long as the
        city took in the runs so far: none should fall in the measured part. A warm-up may take far longer than the
        runs after it, so it only counts while there is nothing better, and then for ten minutes at most."""
        own = self.plan.get("menu_script")
        good = [r for t in compare.Session(self.folder).tries.values() for r in t if r["state"] == "good"]
        last = max((r.get("start_seconds", 0) for r in good if r["plan"] not in ("warm", "check")), default=int(min(limit, 600) if good else limit))
        path = home / "menu.txt"
        path.write_text(Path(own).read_text(encoding="utf-8") if own else "".join(f"{s}s press A\n" for s in range(20, last + 30, 5)), encoding="utf-8")
        return path

    def run(self, step, by_script=False, spared=()):
        """One start of the engine. Leaves a folder with its logs, frame times and run.json, whatever happens.
        `spared`: the doubts (`_judge`) that are only a warning in this run and not a reason to fly it again."""
        number = 1 + len(list(self.folder.glob("runs/*")))
        home = self._own(self.folder / "runs" / f"{number:03}-{step['plan']}-{step['program']}")
        home.mkdir(parents=True)
        zones = plans.parse_route((self.folder / "route.txt").read_text(encoding="utf-8"))
        limit = self.limits.first_start if step["plan"] in ("warm", "check") else self.limits.start
        record = {"step": step["id"], "plan": step["plan"], "program": step["program"], "on": step["on"], "state": "interrupted",
                  "why": "", "warnings": [], "doubts": [], "broke": False, "menu": "script" if by_script else "enter", "started": time.strftime("%Y-%m-%d %H:%M:%S"),
                  "free_ram_gb": round(self.probe.free_ram_gb(), 1), "gpu_before": self.probe.gpu()}
        self.stop_file.unlink(missing_ok=True)
        began, process, page = time.monotonic(), None, None
        try:
            data = self._fresh_data()
            name = f"Local\\ScubaMeasure-{os.getpid()}-{number}"
            page = windows.Page(name)
            env = self.environment(step, home, data, name, self._menu_script(home, limit) if by_script else None)
            command = self.command(step, home, data)
            with open(home / "output.txt", "wb") as output:
                # Its own group: Ctrl+C here is for us, and we close the engine the clean way.
                process = subprocess.Popen(command, cwd=Path(command[0]).parent, env=env, stdin=subprocess.DEVNULL, stdout=output,
                                           stderr=subprocess.PIPE, creationflags=subprocess.CREATE_NEW_PROCESS_GROUP)
            log = Log(process.stderr, home / "engine.log")
            seen = {"samples": 0, "focused": 0, "making": 0, "adherence": 1000, "vram_mib": 0.0, "ram_mib": 0.0, "dropped": [None, 0]}
            why = self._follow(process, log, page, zones, began, limit, seen)
            if not why:
                self._wait_for_frames(home / "frames.txt", log.zones[-1]["end_ms"])
            record["closed"] = self._close(process)
            if record["closed"] == "por la fuerza":
                record["warnings"].append("hubo que cerrarlo por la fuerza")
            elif process.returncode:
                record["warnings"].append(f"dio un error al cerrarse (código {process.returncode & 0xFFFFFFFF:#x})")
            closed_badly = bool(record["warnings"])
            log.thread.join(10)
            if log.world_at:
                record["start_seconds"] = round(log.world_at - began)
            why = why or self._judge(step, home, zones, log, seen, record)
            # A run to be flown again only because of its doubts says nothing against the switches it had on.
            record["broke"] = bool(why) or closed_badly
            record["warnings"] += [text for kind, text in record["doubts"] if kind in spared]
            why = why or "; ".join(text for kind, text in record["doubts"] if kind not in spared)
            record.update(state="failed" if why else "good", why=why, zones=log.zones, exit_code=process.returncode)
        except (OSError, ValueError) as e:
            record.update(state="failed", why=f"no se pudo hacer: {e}")  # not the switches' fault: "broke" stays
        finally:
            if page:
                page.close()
            if process and process.poll() is None:
                self._close(process)
            record["seconds"] = round(time.monotonic() - began)
            (home / "run.json").write_text(json.dumps(record, indent=1, ensure_ascii=False), encoding="utf-8")
        return record

    def _follow(self, process, log, page, zones, began, limit, seen):
        """Until the route ends. Says what went wrong, or None."""
        route = 60 + 1.5 * sum(z["seconds"] + z["settle"] for z in zones) + 60
        moved, frame, pressed, fronted, picture = began, None, 0.0, 0.0, None
        while True:
            now, code = time.monotonic(), process.poll()
            if log.finished:
                return None
            if log.error:
                return f"la cámara de la ruta falló: {log.error}"
            if code is not None:
                log.thread.join(5)
                return None if log.finished else f"el juego se cerró solo (código {code & 0xFFFFFFFF:#x})"
            state = page.read()
            if state:
                if state["present_seq"] != frame:
                    frame, moved = state["present_seq"], now
                if state["making"] or state["flags"] & page.PREWARM:
                    picture = None  # the engine holds the game at its menu while it makes shaders: that is no menu to get past
                elif state["flags"] & page.IN_WORLD:
                    picture = picture or now
                if state["flags"] & page.MENU and not state["flags"] & page.PREWARM and not log.world_at and now - pressed > self.limits.enter:
                    pressed = now
                    self.probe.press_enter(state["hwnd"])
                measuring = any(not z["name"].startswith(plans.WARM) for z in log.zones)
                if log.world_at and not measuring and not state["flags"] & page.FOCUSED and now - fronted > self.limits.front:
                    fronted = now
                    self.probe.to_front(state["hwnd"])
                self._sample(state, page, log, seen)
            if not log.world_at and now - began > limit:
                return f"no llegó a la ciudad en {limit / 60:.0f} minutos"
            if not log.world_at and frame is not None and now - moved > self.limits.frozen:
                return f"el juego se quedó colgado al cargar ({self.limits.frozen:.0f} s sin un fotograma)"
            if not log.world_at and picture and now - picture > self.limits.menu:
                return "no llegó a la ciudad: se quedó en el menú"
            if log.world_at and frame is not None and now - max(moved, log.world_at) > self.limits.stuck:
                return f"el juego se quedó colgado ({self.limits.stuck:.0f} s sin un fotograma)"
            if log.world_at and now - log.world_at > route:
                return "la ruta no terminó a tiempo"
            time.sleep(self.limits.poll)

    @staticmethod
    def _sample(state, page, log, seen):
        """While a measured zone is flown."""
        zone = log.zones[-1] if log.zones else None
        if not zone or zone["end_ms"] or zone["name"].startswith(plans.WARM):
            return
        seen["samples"] += 1
        seen["focused"] += bool(state["flags"] & page.FOCUSED)
        seen["making"] = max(seen["making"], state["making"])
        seen["adherence"] = min(seen["adherence"], state["adherence"])
        seen["vram_mib"] = max(seen["vram_mib"], state["vram_mib"])
        seen["ram_mib"] = max(seen["ram_mib"], state["ram_mib"])
        seen["dropped"] = [state["dropped"] if seen["dropped"][0] is None else seen["dropped"][0], state["dropped"]]
        seen["shown"] = [state["render_w"], state["render_h"], state["shown_per_frame"]]

    def _wait_for_frames(self, path, until):
        """The engine writes its frame times every 5 s: the last ones of the route come after its end."""
        end = time.monotonic() + self.limits.after_route
        while time.monotonic() < end:
            if path.exists():
                with open(path, "rb") as f:
                    f.seek(max(0, path.stat().st_size - 200_000))
                    clocks = re.findall(rb"unix_ms=(\d+)", f.read())
                if clocks and int(clocks[-1]) >= until:
                    return
            time.sleep(min(1, self.limits.poll * 4))

    def _close(self, process):
        """The clean way first (the engine looks for the file and ends as with the close button)."""
        if process.poll() is not None:
            return "sola"
        self.stop_file.write_text("", encoding="utf-8")
        try:
            process.wait(self.limits.close)
            return "bien"
        except subprocess.TimeoutExpired:
            self.probe.end_tree(process.pid)
            try:
                process.wait(30)
            except subprocess.TimeoutExpired:  # the next run waits for it, as for any other game
                pass
            return "por la fuerza"
        finally:
            self.stop_file.unlink(missing_ok=True)

    def _judge(self, step, home, zones, log, seen, record):
        """Whether the run can be used. Says why not, or None, and leaves warnings, and doubts: what makes it unfair to the
        others and may not happen again."""
        warn = record["warnings"].append
        lengths = {z["name"]: z["seconds"] for z in zones}
        if [z["name"] for z in log.zones if z["end_ms"]] != list(lengths):
            return "la ruta quedó a medias"
        for z in log.zones:
            z["seconds"] = lengths[z["name"]]
        path = home / "frames.txt"
        if not path.exists():
            return "el motor no escribió los tiempos (SCUBA_FRAME_TIMES): ¿esta versión los tiene?"
        settings, blocks = frames.read(path)
        lost = [s for s in step["on"] if f"{s}={self.plan['switches'][s]}" not in settings.split()]
        if settings and lost:
            return f"el motor no vio estos interruptores: {', '.join(lost)}"
        if not settings:
            warn("el archivo de tiempos no dice los interruptores: no se han podido comprobar")
        measured = [z for z in log.zones if not z["name"].startswith(plans.WARM)]
        got = frames.cut(blocks, measured)
        for z in measured:
            n = sum(len(v) for (name, _), v in got.items() if name == z["name"])
            if n < 100 or not all(v for (name, _), v in got.items() if name == z["name"]):
                return f"faltan tiempos de la zona {z['name']}"
            if abs(n - z["frames"]) > 0.15 * z["frames"]:
                warn(f"{z['name']}: {n} fotogramas, y la ruta contó {z['frames']}")
        record["fps"] = round(1e6 * sum(map(len, got.values())) / sum(map(sum, got.values())), 1)
        first, last = measured[0]["start_ms"], measured[-1]["end_ms"]
        record["shaders_made"] = made = frames.made(blocks, measured)
        if any(b.startup for b in blocks if first < b.unix_ms <= last):
            record["doubts"].append(["shaders", "aún se hacían los sombreadores del arranque durante la medida"])
        elif max(made, seen["making"]) > self.limits.shaders:
            record["doubts"].append(["shaders", f"se hicieron sombreadores durante la medida ({max(made, seen['making'])})"])
        if seen["samples"]:
            focused = 100 * seen["focused"] / seen["samples"]
            if focused < 95:
                record["doubts"].append(["front", f"el juego estuvo delante solo el {focused:.0f} % del tiempo"])
            if seen["adherence"] < 900:
                warn(f"la cámara se salió de la ruta ({seen['adherence']} de 1000)")
            if seen["dropped"][1] - (seen["dropped"][0] or 0) > 0:
                warn(f"{seen['dropped'][1] - seen['dropped'][0]} dibujos perdidos")
            # The times are of the game's own frames either way; generated ones cost the card, so they have to be asked for.
            asked = self.plan.get("set", {}).get("SCUBA_FRAME_GENERATION", "off") not in ("off", "0", "1", "1x")
            if asked and seen.get("shown", [0, 0, 1])[2] < 2:
                return "se pidieron fotogramas generados y no los hubo"
            if not asked and seen.get("shown", [0, 0, 1])[2] > 1:
                return "había fotogramas generados: la medida no vale"
            record["seen"] = seen
        else:
            warn("sin la página de estado del motor (SCUBA_QA_REMOTE)")
        return None

    # ---- Before a run ----

    def _rubbish(self):
        """An engine of this session that a cut of this program, or one that would not die, left open."""
        for pid, _, path in self.probe.programs({EXE}):
            if path and self.folder / "programs" in Path(path).parents:
                self.say(f"Cerrando un motor de esta medición que quedó abierto ({pid}).")
                self.stop_file.write_text("", encoding="utf-8")
                end = time.monotonic() + self.limits.close
                while time.monotonic() < end and any(p == pid for p, _, _ in self.probe.programs({EXE})):
                    time.sleep(1)
                if any(p == pid for p, _, _ in self.probe.programs({EXE})):
                    self.probe.end_tree(pid)
                self.stop_file.unlink(missing_ok=True)

    def _in_use(self):
        """What else plays or uses the card, and whether it is a game: nothing is measured beside one."""
        other = [name for _, name, _ in self.probe.programs(GAMES)]
        if other:
            return f"hay otro juego abierto ({', '.join(other)})", True
        card = self.probe.gpu()
        if card and card[2] > 3000:
            return f"otro programa ocupa {card[2] / 1024:.1f} GB de la tarjeta", False
        if card and card[1] > 25 and (again := self.probe.gpu()) and again[1] > 25:
            return f"otro programa usa la tarjeta ({again[1]:.0f} %)", False
        return None

    def calm(self):
        """Waits until nothing else plays, memory and processor are quiet and the card no longer cools down. What did
        not calm down in one wait is not given another whole one before every run: that would eat the night."""
        limits, began = self.limits, time.monotonic()
        patience = 0 if self.restless else limits.memory
        self._rubbish()
        while (found := self._in_use()) and not self.park_file.exists():
            why, game = found
            if time.monotonic() - began > (limits.busy if game else patience):
                if game:
                    raise Stop(f"{why} desde hace {limits.busy / 60:.0f} minutos")
                self.notes.append(f"{why}: se siguió igual")
                break
            self.progress(f"esperando: {why}")
            time.sleep(min(20, limits.poll * 80))
        time.sleep(limits.rest)
        began = time.monotonic()
        while (ram := self.probe.free_ram_gb()) < limits.free_ram_gb or self.probe.cpu_busy(min(4, limits.poll * 16)) > 30:
            if time.monotonic() - began > patience or self.park_file.exists():
                self.notes.append(f"el PC no estaba tranquilo (memoria libre {ram:.1f} GB): se siguió igual")
                break
            self.progress(f"esperando a que el PC se calme (memoria libre {ram:.1f} GB)")
            time.sleep(min(10, limits.poll * 40))
        self.restless = bool(self.notes)
        began, before = time.monotonic(), None
        while (card := self.probe.gpu()) and time.monotonic() - began < limits.cool:
            if card[0] <= 50 or (before is not None and before - card[0] < 1):
                break
            before = card[0]
            self.progress(f"dejando enfriar la tarjeta ({card[0]:.0f} °C)")
            time.sleep(min(20, limits.poll * 80))

    # ---- The whole session ----

    def _tries(self, session, step):
        return [r for r in session.tries.get(step["id"], []) if r["state"] == "failed"]

    def _left(self, session, retry):
        return [s for s in self.plan["steps"] if not session.good(s) and (retry or len(self._tries(session, s)) < 2)]

    def progress(self, doing=""):
        session = compare.Session(self.folder)
        left = self._left(session, False)
        # What is still to come takes what the last runs took, the warm-ups aside, and the rest between them.
        runs = [r for t in session.tries.values() for r in t if r["state"] == "good" and r["plan"] != "warm"]
        out = [f'MEDICIÓN "{self.plan["name"]}"', f"Ahora: {time.strftime('%H:%M')}" + (f"  {doing}" if doing else "")]
        if left and runs:
            each = sum(r["seconds"] for r in runs) / len(runs) + self.limits.rest + 30
            end = time.localtime(time.time() + each * len(left))
            out.append(f"Quedan {len(left)} vueltas de unos {each / 60:.0f} minutos: acabará hacia las {time.strftime('%H:%M', end)}"
                       + (" (y cuatro más si hay ganadores)" if self._confirm_open() else ""))
        elif left:
            out.append(f"Quedan {len(left)} vueltas. La hora de acabar se sabrá tras la primera que se mide.")
        out += ["Para parar tras la vuelta de ahora: crea aquí un archivo PARAR.txt", ""]
        for s in self.plan["steps"]:
            tries, good = session.tries.get(s["id"], []), session.good(s)
            last = good or (tries[-1] if tries else None)
            mark = "bien  " if good else "FALLÓ " if last and last["state"] == "failed" else "      "
            line = f"  {s['id']:>3} {mark} {CALLED[s['plan']]:<13} {s['program']}" + (f"  [{', '.join(x.removeprefix('SCUBA_') for x in s['on'])}]" if s["on"] else "")
            if last and last["state"] != "interrupted":
                line += f"  {last['seconds'] / 60:.0f} min" + (f"  {last['fps']} FPS".replace(".", ",") if "fps" in last else "")
                line += "".join(f"\n        aviso: {w}" for w in last.get("warnings", [])) + (f"\n        {last['why']}" if last["why"] else "")
            out.append(line)
        text = "\n".join(out) + "\n"
        new = self.folder / "progreso.tmp"
        new.write_text(text, encoding="utf-8")
        try:
            new.replace(self.folder / "progreso.txt")
        except PermissionError:  # somebody is reading it: next time
            pass
        return text

    def _confirm_open(self):
        return any(s["plan"] == "mixed" for s in self.plan["steps"]) and "confirmed" not in self.plan

    def _confirm(self, session):
        """After the mixed runs: the winners together against none of them, A B B A."""
        try:
            on = compare.winners(compare.analyse(session))
        except (ArithmeticError, LookupError, TypeError, ValueError) as e:
            self.say(f"No se pudo calcular quién gana: {e!r}")
            on = []
        self.plan["confirmed"] = on
        first = 1 + max(s["id"] for s in self.plan["steps"])
        program = session.steps("mixed")[0]["program"]
        if on:
            self.plan["steps"] += [{"id": first + i, "plan": "confirm", "program": program, "on": o} for i, o in enumerate(([], on, on, []))]
        (self.folder / "plan.json").write_text(json.dumps(self.plan, indent=1, ensure_ascii=False), encoding="utf-8")
        self.say(f"Interruptores que merecen cuatro vueltas más: {', '.join(on) if on else 'ninguno'}.")

    def session(self, retry=False):
        """Everything that is left. True when nothing is."""
        lock = open(self.folder / "lock", "w")
        try:
            msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
        except OSError:
            lock.close()
            raise Stop("esta medición ya está en marcha en otra ventana") from None
        self.park_file.unlink(missing_ok=True)
        if retry and not self.plan.get("confirmed"):
            self.plan.pop("confirmed", None)
        self.probe.keep_awake()
        try:
            self._go(retry)
            return True
        finally:
            self.probe.keep_awake(False)
            self.result()
            self.progress("parada" if self._left(compare.Session(self.folder), False) else "terminada")
            lock.close()

    def _go(self, retry):
        in_a_row, again = 0, set()
        while True:
            session = compare.Session(self.folder)
            left = [s for s in self._left(session, retry) if s["id"] not in again]
            if self._confirm_open() and not any(s["plan"] == "mixed" for s in left):
                self._confirm(session)
                continue
            if not left:
                return
            step = left[0]
            # The way past the menu that worked last time; if a try never got to the city, the other one.
            known = [r for t in session.tries.values() for r in t if r["state"] == "good"]
            by_script = bool(known) and max(known, key=lambda r: r["folder"].name)["menu"] == "script"
            tried = self._tries(session, step)
            if tried and "no llegó a la ciudad" in tried[-1]["why"]:
                by_script = tried[-1]["menu"] == "enter"
            # A doubt costs a run once. In a second try it is only said, and also from then on: if flying again did not
            # put it right there, it is how this PC is, and the same for all.
            spared = {kind for r in known if r["plan"] not in ("warm", "check") for kind, _ in r.get("doubts", [])}
            if tried or step["plan"] in ("warm", "check"):
                spared = {"shaders", "front"}
            self.notes = []
            for ready in (lambda: None, self.calm):
                ready()
                if self.park_file.exists():
                    raise Stop("se pidió parar (PARAR.txt)")
            what = f"{CALLED[step['plan']]} {step['program']}"
            self.progress(f"en marcha la vuelta {step['id']} de {len(self.plan['steps'])}: {what}")
            self.say(f"{time.strftime('%H:%M')}  {step['id']}/{len(self.plan['steps'])}  {what} {' '.join(step['on'])}".rstrip())
            record = self.run(step, by_script, spared)
            if self.notes:
                record["warnings"] += self.notes
                home = max((self.folder / "runs").iterdir(), key=lambda p: p.name)
                (home / "run.json").write_text(json.dumps(record, indent=1, ensure_ascii=False), encoding="utf-8")
            if record["state"] == "good":
                in_a_row = 0
                self.say(f"       bien, {record['seconds'] / 60:.0f} min" + "".join(f"\n       aviso: {w}" for w in record["warnings"]))
                self.result()
                continue
            in_a_row += 1
            self.say(f"       {'FALLÓ' if tried or record['broke'] else 'SE REPITE'}: {record['why']}")
            if tried:
                again.add(step["id"])
                if not known:
                    raise Stop(f"la primera vuelta falla siempre ({record['why']}): no tiene sentido seguir")
            if in_a_row >= self.limits.failed_in_a_row:
                raise Stop(f"{in_a_row} fallos seguidos: algo pasa en el PC")

    def result(self):
        """What the runs so far say. The runs cannot be had again and the sums can: a mistake in these ends nothing."""
        session = compare.Session(self.folder)
        if any(r["state"] == "good" and r["plan"] != "warm" for t in session.tries.values() for r in t):
            try:
                compare.write(session, compare.analyse(session))
            except (ArithmeticError, LookupError, OSError, TypeError, ValueError) as e:
                self.say(f"No se pudo calcular el resultado todavía: {e!r}")
