#!/usr/bin/env bash
# Builds one download into dist/. Usage: packaging/package.sh windows|macos|linux
# The file names must match asset_name() in crates/core/src/release.rs.
set -euo pipefail
cd "$(dirname "$0")/.."
target="${CARGO_TARGET_DIR:-target}"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
rm -rf dist/stage && mkdir -p dist/stage
extras() { cp LICENSE THIRD-PARTY.md THIRD-PARTY-LICENSES.txt "$1/"; }
case "$1" in
  windows)
    cargo build --locked --release -p tactical-board
    dir="dist/stage/Tactical Board"; mkdir -p "$dir"
    cp "$target/release/tactical-board.exe" "$dir/"; extras "$dir"
    rm -f dist/tactical-board-windows-x64.zip
    if command -v 7z >/dev/null; then (cd dist/stage && 7z a -bso0 ../tactical-board-windows-x64.zip "Tactical Board")
    else "$SYSTEMROOT/System32/tar.exe" -a -cf dist/tactical-board-windows-x64.zip -C dist/stage "Tactical Board"; fi ;;
  macos)
    export MACOSX_DEPLOYMENT_TARGET=11.0
    for arch in aarch64 x86_64; do cargo build --locked --release -p tactical-board --target $arch-apple-darwin; done
    app="dist/stage/Tactical Board.app"; mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    lipo -create -output "$app/Contents/MacOS/tactical-board" "$target"/{aarch64,x86_64}-apple-darwin/release/tactical-board
    sed "s/VERSION/$version/" packaging/Info.plist > "$app/Contents/Info.plist"
    cp assets/icon.icns "$app/Contents/Resources/"; extras "$app/Contents/Resources"
    codesign --force --deep --sign - "$app"
    ditto -c -k --keepParent "$app" dist/tactical-board-macos-universal.zip ;;
  linux)
    cargo build --locked --release -p tactical-board
    dir=dist/stage/tactical-board; mkdir -p "$dir"
    cp "$target/release/tactical-board" packaging/tactical-board.desktop "$dir/"
    cp assets/icon-512.png "$dir/tactical-board.png"; extras "$dir"
    tar -C dist/stage -czf dist/tactical-board-linux-x64.tar.gz tactical-board ;;
  *) echo "usage: $0 windows|macos|linux" >&2; exit 2 ;;
esac
ls -l dist
