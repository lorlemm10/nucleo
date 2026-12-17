#!/usr/bin/env bash
# Publica Núcleo en GitHub: crea el repositorio (si no existe), sube main y el tag,
# y crea la release v0.1.0 con Nucleo-Setup.exe y el ZIP portable.
#
# Requisitos: git, GitHub CLI (gh) y una sesión iniciada: gh auth login
# Uso: bash scripts/publish-github.sh [nombre-del-repositorio]
set -euo pipefail
cd "$(dirname "$0")/.."

REPO_NAME="${1:-nucleo}"
TAG="v0.1.0"
SETUP="dist/Nucleo-Setup.exe"
ZIP="dist/Nucleo-0.1.0-win64.zip"
NOTES="docs/release-v0.1.0.md"

GH="$(command -v gh 2>/dev/null || true)"
if [ -z "$GH" ] && [ -x "$HOME/.local/tools/gh/bin/gh.exe" ]; then
  GH="$HOME/.local/tools/gh/bin/gh.exe"
fi
if [ -z "$GH" ]; then
  echo "Falta GitHub CLI (gh). Instálalo desde https://cli.github.com/ y ejecuta: gh auth login" >&2
  exit 1
fi
if ! "$GH" auth status >/dev/null 2>&1; then
  echo "==> Iniciando sesión en GitHub (se abre el navegador; autoriza el código que aparece)"
  "$GH" auth login --hostname github.com --git-protocol https --web
fi
if ! git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  echo "Esta carpeta no es un repositorio git." >&2
  exit 1
fi
if [ -n "$(git status --porcelain)" ]; then
  echo "Hay cambios sin confirmar. Haz commit antes de publicar." >&2
  exit 1
fi
if [ ! -f "$SETUP" ] || [ ! -f "$ZIP" ]; then
  echo "==> Faltan los archivos de la release; ejecutando scripts/package.sh"
  bash scripts/package.sh
fi

if ! git remote get-url origin >/dev/null 2>&1; then
  echo "==> Creando repositorio público $REPO_NAME en GitHub"
  "$GH" repo create "$REPO_NAME" --public --source=. --remote=origin \
    --description "Núcleo: navegador web ligero para Windows escrito en Rust, con los motores Tor (DuckDuckGo) y Chrononium (Google)" \
    --push
else
  echo "==> Subiendo main a origin"
  git push -u origin main
fi

echo "==> Subiendo el tag $TAG"
git push origin "$TAG"

if "$GH" release view "$TAG" >/dev/null 2>&1; then
  echo "==> La release $TAG ya existe; actualizando archivos"
  "$GH" release upload "$TAG" "$SETUP" "$ZIP" --clobber
else
  echo "==> Creando la release $TAG"
  "$GH" release create "$TAG" "$SETUP" "$ZIP" \
    --title "Núcleo 0.1.0" \
    --notes-file "$NOTES"
fi

URL=$("$GH" release view "$TAG" --json url -q .url)
echo "Listo: $URL"
