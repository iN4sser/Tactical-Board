#!/usr/bin/env bash
# Unpacks a download the way a user would, exports from it, then lets it update itself.
# Usage: packaging/check.sh windows|macos|linux
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD; work=$(mktemp -d); trap 'rm -rf "$work"' EXIT; cd "$work"
case "$1" in
  windows) a=tactical-board-windows-x64.zip; bin="Tactical Board/tactical-board.exe"
    if command -v 7z >/dev/null; then 7z x -bso0 "$root/dist/$a"; else unzip -q "$root/dist/$a"; fi ;;
  macos) a=tactical-board-macos-universal.zip; bin="Tactical Board.app/Contents/MacOS/tactical-board"
    ditto -x -k "$root/dist/$a" .; codesign --verify --deep --strict "Tactical Board.app"; lipo -archs "$bin" ;;
  linux) a=tactical-board-linux-x64.tar.gz; bin=tactical-board/tactical-board; tar xzf "$root/dist/$a" ;;
esac
cp "$root/packaging/example.tboard" .
"./$bin" --version
"./$bin" --export board.png example.tboard 2 3d
"./$bin" --export move.mp4 example.tboard 2
"./$bin" --export boards.pdf example.tboard
for f in board.png move.mp4 boards.pdf; do test "$(wc -c < $f)" -gt 20000 || { echo "$f is too small"; exit 1; }; done
cp "$root/dist/$a" .
"./$bin" --test-update "$a"
"./$bin" --version
echo "The $1 download works and can update itself."
