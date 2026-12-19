#!/usr/bin/env bash
# Rebuild Núcleo, the installer and the portable ZIP.
# Usage: bash scripts/package.sh   (with cargo and windres in PATH)
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)"
if [ -z "$VERSION" ]; then
  echo "Could not read the version from Cargo.toml" >&2
  exit 1
fi
ZIP="dist/Nucleo-${VERSION}-win64.zip"

echo "==> Building Núcleo (release)"
cargo build --release

echo "==> Preparing dist/Nucleo"
mkdir -p dist/Nucleo
cp target/release/nucleo.exe dist/Nucleo/nucleo.exe
cp target/release/build/webview2-com-sys/*/out/x64/WebView2Loader.dll dist/Nucleo/WebView2Loader.dll

echo "==> Building installer"
(cd installer && cargo build --release)
cp installer/target/release/nucleo-setup.exe dist/Nucleo-Setup.exe

echo "==> Creating portable ZIP"
rm -rf dist/portable/Nucleo
mkdir -p dist/portable/Nucleo
cp dist/Nucleo/nucleo.exe dist/Nucleo/WebView2Loader.dll dist/portable/Nucleo/
cp packaging/README.txt dist/portable/Nucleo/README.txt
rm -f "$ZIP"
powershell.exe -NoProfile -Command "Compress-Archive -Path 'dist/portable/Nucleo' -DestinationPath '${ZIP}' -CompressionLevel Optimal -Force"

echo "==> Done"
ls -lh dist/Nucleo-Setup.exe "$ZIP" dist/Nucleo/nucleo.exe dist/Nucleo/WebView2Loader.dll
