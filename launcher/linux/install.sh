#!/usr/bin/env bash
# Builds the launcher from this repository and installs it for this user, without administrator rights.
# Run it again after `git pull` to update. `bash launcher/linux/install.sh --remove` takes it away.
set -euo pipefail

usage() {
    echo 'Usage: bash launcher/linux/install.sh [--remove]'
    echo 'Builds the launcher and installs it for this user. Run it again to update.'
    echo '--remove takes the launcher away and keeps the game data.'
}

remove=
case $#:${1:-} in
    0:) ;;
    1:--remove) remove=1 ;;
    1:-h | 1:--help) usage; exit 0 ;;
    *) usage >&2; exit 2 ;;
esac

if [[ $EUID == 0 ]]; then
    echo 'Run this as your own user, without sudo. It installs the launcher for that user only.' >&2
    exit 1
fi

[[ ${HOME:-} == /* ]] || { echo 'HOME must be an absolute path.' >&2; exit 1; }
data=${XDG_DATA_HOME:-$HOME/.local/share}
[[ $data == /* ]] || { echo 'XDG_DATA_HOME must be an absolute path.' >&2; exit 1; }
name=victory-suspect-launcher
program=$HOME/.local/bin/$name
hicolor=$data/icons/hicolor
icon=$hicolor/256x256/apps/$name.png
entry=$data/applications/$name.desktop
# Hidden: gives the game's window (Wine's class victory-suspect.exe) a name and an icon in docks and taskbars.
window_entry=$data/applications/victory-suspect.desktop

if [[ $remove ]]; then
    rm -f -- "$program" "$icon" "$entry" "$window_entry"
    rm -rf -- "$data/com.suspect.victory.launcher"
    kept=${VICTORY_SUSPECT_HOME:-$data/VIctorySuspect}
    echo "Removed the launcher. Engine versions, saved games and caches in $kept are kept."
    exit 0
fi

if ! command -v cargo >/dev/null; then
    echo 'cargo was not found. Install Rust 1.98 or newer, then run this again: see launcher/linux/README.md.' >&2
    exit 1
fi
if ! pkg-config --exists webkit2gtk-4.1 2>/dev/null; then
    echo 'The webkit2gtk-4.1 development files were not found through pkg-config.' >&2
    echo 'Install them, then run this again: see launcher/linux/README.md.' >&2
    exit 1
fi

here=$(dirname -- "$(readlink -f -- "${BASH_SOURCE[0]}")")
repo=$(cd -- "$here/../.." && pwd)
client="$repo/launcher-linux/src-tauri"
target=${CARGO_TARGET_DIR:-$repo/target/launcher-linux}
[[ $target == /* ]] || target=$PWD/$target
host=$(rustc -vV | sed -n 's/^host: //p')
echo 'Building the launcher. The first build takes a few minutes.'
(
    cd -- "$client"
    # --target keeps cargo's build.target from moving or changing the build.
    CARGO_TARGET_DIR=$target cargo build --release --locked --target "$host" --features tauri/custom-protocol
)

install -D -m 0755 -- "$target/$host/release/$name" "$program"
install -D -m 0644 -- "$client/icons/icon.png" "$icon"
# GTK trusts an existing user icon cache, which does not list the new icon.
if [[ -f $hicolor/icon-theme.cache ]]; then
    gtk-update-icon-cache -q -t -f -- "$hicolor" 2>/dev/null || touch -- "$hicolor"
fi

# A desktop entry's Exec quotes "\", `, $ and " with \, then escapes \ and % once more.
quoted=$program
for c in '\' '`' '$' '"'; do quoted=${quoted//"$c"/"\\$c"}; done
quoted=${quoted//'\'/'\\'}
quoted=${quoted//'%'/'%%'}
mkdir -p -- "${entry%/*}"
for e in "$entry" "$window_entry"; do
    template=$(<"$here/${e##*/}")
    printf '%s\n' "${template//@PROGRAM@/"$quoted"}" > "$e"
    chmod 0644 -- "$e"
done

if ! command -v umu-run >/dev/null; then
    echo 'Warning: umu-run was not found. The launcher needs it to start the game: see launcher/linux/README.md.' >&2
fi
case :$PATH: in
    *":$HOME/.local/bin:"* | *":$HOME/.local/bin/:"*) ;;
    *) echo "Note: $HOME/.local/bin is not in PATH. The menu entry works anyway." >&2 ;;
esac
echo "Installed $program. Start \"VIctory Suspect Launcher\" from the applications menu."
