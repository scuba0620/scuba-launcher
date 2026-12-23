# SPDX-License-Identifier: GPL-3.0-or-later
"""Stands in for the engine in the tests: the same variables, messages, frame time file, state page and stop file.
What each start does comes from the lines of $FAKE_STARTS, one per start; the last one goes on for ever."""
import mmap
import os
import struct
import sys
import time
from pathlib import Path

env = os.environ
starts = Path(env["FAKE_STARTS"])
lines = starts.read_text().split()
how = lines[0]
if len(lines) > 1:
    starts.write_text("\n".join(lines[1:]))
with open(env["FAKE_SEEN"], "a", encoding="utf-8") as f:
    f.write(repr({k: v for k, v in env.items() if k.startswith(("SUSPECT_", "VICTORY_"))}) + "\n")
# Saves change while playing: the next run must not see it.
save = Path(env["SUSPECT_DATA_DIR"]) / "save.txt"
assert save.read_text() == "as it was", save.read_text()
save.write_text("played")

page = mmap.mmap(-1, 4096, tagname=env["SUSPECT_QA_REMOTE"])
stop, out = Path(env["SUSPECT_PGO_STOP_FILE"]), Path(env["SUSPECT_FRAME_TIMES"])
seq, front, making, made = 0, how != "behind", 0, 0
zones = [l.split()[1:] for l in Path(env["SUSPECT_BENCH_ROUTE"]).read_text().splitlines() if l.startswith("zone")]
clock = lambda: time.time() * 1000  # noqa: E731


def show(phase=0):
    global seq
    seq += 2
    struct.pack_into("<II", page, 4, 1, 4096)
    struct.pack_into("<Q", page, 0x30, seq)
    struct.pack_into("<I", page, 0x44, front | (2 if phase else 8))
    struct.pack_into("<I", page, 0x88, making)
    struct.pack_into("<III", page, 0x110, phase, 0, 1000)
    struct.pack_into("<I", page, 0xA0, 1)
    struct.pack_into("<Q", page, 0x10, seq)


def wait(seconds, phase=0, frozen=False):
    end = time.time() + seconds
    while time.time() < end:
        if not frozen:
            show(phase)
        if stop.exists() and how != "stubborn":
            sys.exit(3 if how == "badend" else 0)
        time.sleep(0.01)


def say(text):
    print("bench_route: " + text, file=sys.stderr, flush=True)


wait(0.2)
if how in ("never", "menu") and "SUSPECT_INPUT_SCRIPT" not in env:
    wait(60, 1 if how == "menu" else 0)
if how == "early":
    sys.exit(7)
if how == "loadhang":
    wait(60, 0, True)
if how == "held":  # at its menu, with a 3D picture, while the engine makes shaders for longer than a menu may take
    making = 500
    wait(1.6, 1)
    making = 0
say("world shown; entering zone 1 in 0.1s")
if how == "error":
    say("ERROR: camera failed to take over: thread_id=7")
    wait(60)
if how == "hang":
    wait(60, 3, True)
fast = 0.9 if "SUSPECT_FAST" in env else 1.0
text = "" if how == "notold" else f"# settings {' '.join(f'{k}={v}' for k, v in sorted(env.items()) if k.startswith('SUSPECT_') and ':' not in v and chr(92) not in v)}\n"
if how == "deaf":
    text = "# settings SUSPECT_OTHER=1\n"
for name, seconds in zones:
    say(f"zone 1 '{name}' start")
    begin = clock()
    wait(float(seconds), 3)
    if how == "crash" and not name.startswith("calentar"):
        os._exit(0xC5)
    end = clock()
    us = int(4000 * fast)
    n = int((end - begin) * 1000 / us)
    say(f"zone 1 '{name}' end: {n} frames in {seconds}s, 1.0 fps avg")
    made += 50 if how == "shaders" and not name.startswith("calentar") else 5
    text += f"# 1.0 startup=0 made_in_play={made} unix_ms={round(end)}\n" + f"{us}\n" * n
say("finished: 2 zones")
if how != "nofile":
    out.write_text(text + f"# 9.0 startup=0 made_in_play={made} unix_ms={round(clock()) + 5000}\n4000\n")
wait(3600, 4)