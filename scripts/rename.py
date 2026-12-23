#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Gives a source tree of VIctory Suspect Scuba's names: texts, program, files, variables, crates.

    python3 scripts/rename.py [folder]      # everything git tracks below it; running it twice changes nothing more

To bring in a later release of VIctory Suspect: put its tree on the branch `upstream`, run this over it, commit, and
merge that branch. Both sides then have the same names and only real changes meet.

Only for a tree as VIctory Suspect publishes it: in this one, what still says VIctory Suspect says it on purpose.

Left as they are, on purpose:
- licences, notices, credits and addresses on the web: whose work this is stays said;
- byte strings (b"...") that mark files and keys of the shader cache: a cache made before stays good;
- lines with `keep-name`.
"""
import os, re, subprocess, sys

ROOT = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), '..'))
KEEP_FILES = re.compile(r'(^|/)(LICENSE|LICENCE|NOTICE|COPYING|AUTHORS|CREDITS)[^/]*$|(^|/)(licenses|third-party)/|^engine/docs/|^vise/|^README\.md$|^scripts/rename\.py$', re.I)
KEEP_PLACE = re.compile(r'^vise/|^engine/docs/|^scripts/rename\.py$')
BINARY = re.compile(r'\.(bin|dll|dxil|rootsig|dat|ico|png|jpg|woff2?|ttf|exe|asi|zip|gz|spv)$', re.I)
KEEP_LINE = re.compile(r'keep-name|https?://|github\.com|SPDX-|Copyright|\(c\) 20|©')
# A byte string, except one that is a variable's name.
KEEP_PART = re.compile(r'\bbr?"(?!SUSPECT_)[^"]*"')
NAMES = [
    ('VIctorySuspect', 'ScubaPrivate2'), ('VIctory-Suspect', 'Scuba-Private'), ('VIctory Suspect', 'Scuba'),
    ('Victory Suspect', 'Scuba'), ('VICTORY SUSPECT', 'SCUBA'), ('victory suspect', 'scuba'),
    ('victory-suspect', 'scuba-engine'), ('victory_suspect', 'scuba_engine'), ('VICTORY_SUSPECT', 'SCUBA_ENGINE'),
    ('com.suspect.victory', 'com.scuba.private2'), ('suspect.victory', 'scuba.private2'),
    ('VIctory Adaptive', 'Scuba Adaptive'), ('VICTORY_', 'SCUBA_'),
    ('SUSPECT', 'SCUBA'), ('Suspect', 'Scuba'),
]
WORD = re.compile(r'suspect(?!ed|ing)')

def names(text):
    for a, b in NAMES:
        text = text.replace(a, b)
    return WORD.sub('scuba', text)

def line(text):
    if KEEP_LINE.search(text):
        return text
    out, at = [], 0
    for kept in KEEP_PART.finditer(text):
        out += [names(text[at:kept.start()]), kept.group()]
        at = kept.end()
    return ''.join(out + [names(text[at:])])

def main():
    files = subprocess.run(['git', 'ls-files', '-z'], cwd=ROOT, capture_output=True, check=True).stdout.decode().split('\0')[:-1]
    changed = moved = 0
    for name in files:
        path = os.path.join(ROOT, name)
        if not os.path.isfile(path) or KEEP_PLACE.search(name):
            continue
        if not KEEP_FILES.search(name) and not BINARY.search(name):
            with open(path, 'rb') as f:
                raw = f.read()
            try:
                new = b''.join(line(part.decode('utf-8')).encode('utf-8') for part in raw.splitlines(keepends=True))
            except UnicodeDecodeError:
                new = raw
            if new != raw:
                with open(path, 'wb') as f:
                    f.write(new)
                changed += 1
        to = names(name)
        if to != name:
            os.makedirs(os.path.dirname(os.path.join(ROOT, to)), exist_ok=True)
            os.replace(path, os.path.join(ROOT, to))
            moved += 1
    for folder, _, _ in os.walk(ROOT, topdown=False):
        if '/.git' not in folder and not os.listdir(folder):
            os.rmdir(folder)
    print(f'{changed} files changed, {moved} moved')

main()
