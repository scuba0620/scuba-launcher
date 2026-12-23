#!/bin/sh
# Builds scuba-dlss5.dll into ../launcher/src-tauri/addon (needs mingw-w64).
set -e
cd "$(dirname "$0")"; o=${TMPDIR:-/tmp}/scuba-addon; mkdir -p "$o" ../launcher/src-tauri/addon
for f in hook buffer trampoline hde/hde64 hde/hde32; do x86_64-w64-mingw32-gcc -O2 -c minhook/src/$f.c -o "$o/$(basename $f).o"; done
x86_64-w64-mingw32-g++ -std=c++17 -O2 -shared -static -s -o ../launcher/src-tauri/addon/scuba-dlss5.dll fix.cpp "$o"/*.o -lole32 -luuid -luser32
cp scuba-dlss5.ini ../launcher/src-tauri/addon/
