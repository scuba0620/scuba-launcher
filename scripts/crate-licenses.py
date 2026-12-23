# SPDX-License-Identifier: GPL-3.0-or-later
"""Writes the licences of what is compiled into the two programs:

  crates-engine.txt           the Rust crates in victory-suspect.exe, and the code ported into its source
  crates-launcher.txt         the Rust crates in VIctory-Suspect-Launcher.exe, and Microsoft's WebView2 loader
  rust-standard-library.html  the Rust project's own notices for the standard library in both

    python -I scripts\crate-licenses.py <repository> <output folder>

Standard library only. Builds nothing, changes nothing in the repository, uses no network
(cargo metadata and cargo tree, --locked --offline). A text that repeats is written once and referred to.
Ends with code 1 when a crate is left without a licence text, so that a release is not made without it.
"""
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys

TARGET = "x86_64-pc-windows-msvc"
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
PROGRAMS = [
    # title, manifest, package, extra cargo arguments (as scripts/build-*.ps1 build them), output
    ("victory-suspect.exe", "engine/Cargo.toml", "suspect", [], "crates-engine.txt"),
    ("VIctory-Suspect-Launcher.exe", "launcher/src-tauri/Cargo.toml", "victory-suspect-launcher",
     ["--features", "tauri/custom-protocol"], "crates-launcher.txt"),
]
# The whole name, or the name before the first separator, says that a file is a licence or a notice.
LICENCE_NAME = re.compile(
    r"^(?:(?:un)?licen[cs]es?|copying|copyright|notices?|third[-_]?party[-_]?(?:notices?|licen[cs]es?)|patents|"
    r"authors|contributors|attributions?|credits)(?:[-_.].*)?$|^(?:mit|apache|bsd|zlib|boost)[-_.]?licen[cs]e.*$|"
    r"^.*[-_.](?:licen[cs]e|copying)(?:\.(?:txt|md))?$", re.I)
NOT_TEXT = re.compile(r"\.(?:rs|py|toml|json|html?|js|ts|c|h|cc|cpp|hpp|sh|ps1|ya?ml|png|svg|pdf|lock|exe|dll|lib)$", re.I)
SKIP_DIRS = {".git", "target", "node_modules", "tests", "test", "benches", "examples", "fuzz"}

MIT = """MIT License

%s

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the Software without restriction, including without limitation the
rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit
persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the
Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""

WEBVIEW2 = """Copyright (C) Microsoft Corporation. All rights reserved.

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the
following conditions are met:

   * Redistributions of source code must retain the above copyright notice, this list of conditions and the following
disclaimer.
   * Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following
disclaimer in the documentation and/or other materials provided with the distribution.
   * The name of Microsoft Corporation, or the names of its contributors may not be used to endorse or promote products
derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES,
INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY,
WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF
THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE."""

# Crates whose package carries no licence text. Either the text of a crate of the same licence (and, where the
# copyright line matters, of the same repository), or the licence they declare with their own copyright line.
SAME_AS = {
    "alloc-stdlib": ("alloc-no-stdlib", "the same repository and author"),
    "selectors": ("cssparser", "the same licence, Mozilla Public License 2.0"),
}
MIT_OF = {
    "webview2-com": "Copyright (c) the webview2-rs authors (https://github.com/wravery/webview2-rs)",
    "webview2-com-sys": "Copyright (c) the webview2-rs authors (https://github.com/wravery/webview2-rs)",
    "iced-x86": None,  # read from its own source
}
# Code of others inside the engine's own source files: (title, file, first words of the notice, last words).
PORTED = [
    ("AMD address library (addrlib, from Mesa): the texture layouts in crates/suspect-formats/src/texture.rs",
     "engine/crates/suspect-formats/src/texture.rs", "Copyright (C) 2007-", "EXPRESS OR IMPLIED."),
    ("Mesa's ACO compiler (aco_opcodes.py): the opcode names in crates/suspect-shader/src/gfx10/opcodes.rs",
     "engine/crates/suspect-shader/src/gfx10/opcodes.rs", "Copyright (c) 2018 Valve", "IN THE SOFTWARE."),
]


def run(command, folder=None):
    done = subprocess.run(command, capture_output=True, cwd=folder)
    if done.returncode:
        raise SystemExit("%s failed:\n%s" % (" ".join(command[:2]), done.stderr.decode("utf-8", "replace")))
    return done.stdout.decode("utf-8")


def cargo_tree(manifest, package, extra):
    """(name, version) of what `cargo tree` gives for this package alone: the features of the build
    and not those that the other members of the workspace would add."""
    found = set()
    for line in run(["cargo", "tree", "--locked", "--offline", "--target", TARGET, "--manifest-path", str(manifest), "-p",
                     package, "-e", "normal", "--prefix", "none", "--no-dedupe", "-f", "{p}", *extra]).splitlines():
        match = re.match(r"^(\S+) v(\S+)", line.strip())
        if match:
            found.add((match[1], match[2]))
    return found


def is_proc_macro(package):
    return any("proc-macro" in target["kind"] for target in package["targets"])


def linked(metadata, name):
    """What the program reaches through normal dependencies; proc-macros are not linked, nor what only they need."""
    packages = {package["id"]: package for package in metadata["packages"]}
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    root = next(package["id"] for package in metadata["packages"]
                if package["name"] == name and package["source"] is None)
    seen, todo = set(), [root]
    while todo:
        current = todo.pop()
        if current in seen:
            continue
        seen.add(current)
        for dep in nodes[current]["deps"]:
            if any(kind["kind"] is None for kind in dep["dep_kinds"]) and not is_proc_macro(packages[dep["pkg"]]):
                todo.append(dep["pkg"])
    return root, [packages[i] for i in seen]


def read_text(path):
    raw = path.read_bytes()
    try:
        text = raw.decode("utf-8-sig")
    except UnicodeDecodeError:
        text = raw.decode("cp1252", "replace")
    return "\n".join(line.rstrip() for line in text.replace("\r\n", "\n").replace("\r", "\n").split("\n")).strip("\n")


def licence_files(package):
    folder = pathlib.Path(package["manifest_path"]).parent
    found = []
    for base, dirs, files in os.walk(folder):
        dirs[:] = sorted(d for d in dirs if d.lower() not in SKIP_DIRS)
        inside_licence_dir = pathlib.Path(base) != folder and re.match(r"^licen[cs]es?$", pathlib.Path(base).name, re.I)
        for file in sorted(files):
            if not NOT_TEXT.search(file) and (LICENCE_NAME.match(file) or inside_licence_dir):
                found.append(pathlib.Path(base) / file)
    named = package.get("license_file")
    if named:
        path = (folder / named).resolve()
        if path.is_file() and path not in [p.resolve() for p in found]:
            found.append(path)
    out = []
    for path in found:
        text = read_text(path)
        # A file of a couple of words is a pointer ("../LICENSE"), not a text.
        if len(text) >= 40:
            out.append((path.relative_to(folder).as_posix() if path.is_relative_to(folder) else path.name, text))
    return out


def without_text(package, others):
    """The texts of a crate that carries none, with what to say of where they come from."""
    name = package["name"]
    if name in SAME_AS:
        other, why = SAME_AS[name]
        for candidate in others:
            if candidate["name"] == other and candidate["license"] == package["license"]:
                return [("the crate carries none; from %s, %s" % (other, why), text) for _, text in licence_files(candidate)]
    if name in MIT_OF and package["license"] == "MIT":
        line = MIT_OF[name]
        if line is None:
            source = read_text(pathlib.Path(package["manifest_path"]).parent / "src" / "lib.rs")
            match = re.search(r"Copyright \([Cc]\)[^\n]+", source)
            line = match[0].strip() if match else None
        if line:
            return [("the crate carries none; the MIT licence it declares", MIT % line)]
    return []


def notice_in_source(path, first, last):
    lines = [re.sub(r"^\s*//[!/]? ?", "", line) for line in read_text(path).split("\n")]
    start = next((i for i, line in enumerate(lines) if line.startswith(first)), None)
    end = next((i for i, line in enumerate(lines) if start is not None and i > start and line.rstrip().endswith(last)), None)
    if end is None:
        raise SystemExit("the notice of %s is not where it was" % path.name)
    return "\n".join(lines[start:end + 1])


def main():
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    repository, out = pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    home = pathlib.Path.home()
    private = {p.lower() for p in (str(home), home.as_posix(), home.name, str(repository), repository.as_posix()) if len(p) > 3}
    rustc = run(["rustc", "--version"], repository / "engine").split(" (")[0].strip()
    sysroot = pathlib.Path(run(["rustc", "--print", "sysroot"], repository / "engine").strip())
    incomplete = []

    for title, manifest, name, extra, output in PROGRAMS:
        metadata = json.loads(run(["cargo", "metadata", "--format-version", "1", "--locked", "--offline", "--filter-platform",
                                   TARGET, "--manifest-path", str(repository / manifest), *extra]))
        root, packages = linked(metadata, name)
        built = cargo_tree(repository / manifest, name, extra)
        third = [p for p in packages if p["source"] is not None]
        left_out = sorted("%s %s" % (p["name"], p["version"]) for p in third if (p["name"], p["version"]) not in built)
        third = sorted((p for p in third if (p["name"], p["version"]) in built), key=lambda p: (p["name"].lower(), p["version"]))
        own = sorted(p["name"] for p in packages if p["source"] is None and p["id"] != root)
        elsewhere = ["%s %s" % (p["name"], p["version"]) for p in third if p["source"] != CRATES_IO]

        texts, order, body, none, filled = {}, [], [], [], []

        def number_of(text):
            key = hashlib.sha256(" ".join(text.split()).encode("utf-8")).hexdigest()
            if key not in texts:
                texts[key] = (len(order) + 1, text)
                order.append(key)
            return texts[key][0]

        for package in third:
            label = "%s %s" % (package["name"], package["version"])
            lines = [label, "  Licence: %s" % (package["license"] or ("see " + str(package.get("license_file")))),
                     "  Source: https://crates.io/crates/%s/%s" % (package["name"], package["version"])]
            if package["repository"]:
                lines.append("  Repository: %s" % package["repository"])
            if package["authors"]:
                lines.append("  Authors: %s" % ", ".join(re.sub(r"\s*<[^>]*>", "", a) for a in package["authors"]))
            files = licence_files(package)
            if not files:
                files = without_text(package, third)
                (filled if files else none).append("%s (%s)" % (label, package["license"]))
            for shown, text in files:
                lines.append("  Text %d: %s" % (number_of(text), shown))
            body.append("\n".join(lines))

        others = ["Rust standard library (%s)\n  Licence: MIT OR Apache-2.0, with parts under other free licences\n"
                  "  Copyright: The Rust Project Developers (see https://thanks.rust-lang.org)\n"
                  "  Its notices: rust-standard-library.html, in this folder" % rustc]
        if output == "crates-engine.txt":
            for what, file, first, last in PORTED:
                others.append("%s\n  Licence: MIT\n  Text %d: the notice in that file"
                              % (what, number_of(notice_in_source(repository / file, first, last))))
            others.append("libdeflate, Opus, D3D12 Memory Allocator and VI-Ultrawide\n  Their licences are in files of their own, in this folder")
        if any(p["name"] == "webview2-com-sys" for p in third):
            others.append("Microsoft Edge WebView2 SDK: its loader (WebView2LoaderStatic.lib, carried by webview2-com-sys)\n"
                          "  Licence: BSD-3-Clause\n  Text %d: the licence of Microsoft's package" % number_of(WEBVIEW2))

        head = [title + " - libraries compiled into it", "=" * 60, "",
                "%d Rust crates, with the licence each one declares and the texts its package carries. They are used as" % len(third),
                "published, and the source of each is at the address given.",
                "Texts that are the same are written once, at the end, and named by number.",
                "The program's own crates (%s) are GPL-3.0-or-later: see LICENSE and NOTICE.md." % ", ".join([name] + own),
                "Where a crate offers a choice of licences (OR), it is used under one that GPL-3.0-or-later can include.",
                "", "", "NOT CRATES", "-" * 60, ""]
        whole = "\n".join(head) + "\n\n".join(others) + "\n\n\nCRATES\n" + "-" * 60 + "\n\n" + "\n\n".join(body)
        whole += "\n\n\nTEXTS\n" + "=" * 60 + "\n"
        for key in order:
            whole += "\n\n----- Text %d -----\n\n%s\n" % texts[key]
        leaks = [p for p in private if p in whole.lower()]
        if leaks:
            raise SystemExit("a name or path of this PC is in %s: not written" % output)
        (out / output).write_bytes(whole.encode("utf-8"))

        licences = {}
        for package in third:
            licences.setdefault(package["license"] or "(none declared)", []).append("%s %s" % (package["name"], package["version"]))
        print("== %s: %d crates, %d texts, %d bytes -> %s" % (title, len(third), len(order), len(whole.encode("utf-8")), output))
        print("   in the workspace's graph but not in this build (left out): %s" % (", ".join(left_out) or "none"))
        print("   not from crates.io: %s" % (", ".join(elsewhere) or "none"))
        print("   carried no text, filled in: %s" % ("; ".join(filled) or "none"))
        print("   WITHOUT A TEXT: %s" % ("; ".join(none) or "none"))
        for licence in sorted(licences):
            print("   [%d] %s: %s" % (len(licences[licence]), licence, ", ".join(licences[licence][:5]) + (" ..." if len(licences[licence]) > 5 else "")))
        incomplete += none

    notices = sysroot / "share" / "doc" / "rust" / "COPYRIGHT-library.html"
    if not notices.is_file():
        raise SystemExit("the toolchain has no COPYRIGHT-library.html (rustup component add rust-docs)")
    page = read_text(notices).lower()
    if any(p in page for p in private):
        raise SystemExit("a name or path of this PC is in the standard library's notices: not copied")
    shutil.copyfile(notices, out / "rust-standard-library.html")
    print("== Rust standard library (%s): %d bytes -> rust-standard-library.html" % (rustc, notices.stat().st_size))
    if incomplete:
        sys.exit(1)


if __name__ == "__main__":
    main()
