#!/usr/bin/env bash
# Reconstruye Núcleo, el instalador y el ZIP portable.
# Uso: bash scripts/package.sh   (con cargo y windres en el PATH)
set -euo pipefail
cd "$(dirname "$0")/.."

echo "==> Compilando Núcleo (release)"
cargo build --release

echo "==> Preparando dist/Nucleo"
mkdir -p dist/Nucleo
cp target/release/nucleo.exe dist/Nucleo/nucleo.exe
cp target/release/build/webview2-com-sys/*/out/x64/WebView2Loader.dll dist/Nucleo/WebView2Loader.dll

echo "==> Compilando instalador"
(cd installer && cargo build --release)
cp installer/target/release/nucleo-setup.exe dist/Nucleo-Setup.exe

echo "==> Creando ZIP portable"
rm -rf dist/portable/Nucleo
mkdir -p dist/portable/Nucleo
cp dist/Nucleo/nucleo.exe dist/Nucleo/WebView2Loader.dll dist/portable/Nucleo/
cp packaging/LEEME.txt dist/portable/Nucleo/LEEME.txt
rm -f dist/Nucleo-0.1.0-win64.zip
powershell.exe -NoProfile -Command "Compress-Archive -Path 'dist/portable/Nucleo' -DestinationPath 'dist/Nucleo-0.1.0-win64.zip' -CompressionLevel Optimal -Force"

echo "==> Listo"
ls -lh dist/Nucleo-Setup.exe dist/Nucleo-0.1.0-win64.zip dist/Nucleo/nucleo.exe dist/Nucleo/WebView2Loader.dll
