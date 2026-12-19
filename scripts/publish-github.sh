#!/usr/bin/env bash
# Publish Núcleo on GitHub: create the repository (if needed), push main and the tag,
# and create the release for the version in Cargo.toml with Nucleo-Setup.exe and the portable ZIP.
#
# Requirements: git, GitHub CLI (gh) and a signed-in session: gh auth login
# Usage: bash scripts/publish-github.sh [repository-name]
set -euo pipefail
cd "$(dirname "$0")/.."

REPO_NAME="${1:-nucleo}"
VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)"
if [ -z "$VERSION" ]; then
  echo "Could not read the version from Cargo.toml" >&2
  exit 1
fi
TAG="v$VERSION"
SETUP="dist/Nucleo-Setup.exe"
ZIP="dist/Nucleo-${VERSION}-win64.zip"
NOTES="docs/release-v${VERSION}.md"

GH="$(command -v gh 2>/dev/null || true)"
if [ -z "$GH" ] && [ -x "$HOME/.local/tools/gh/bin/gh.exe" ]; then
  GH="$HOME/.local/tools/gh/bin/gh.exe"
fi
if [ -z "$GH" ]; then
  echo "GitHub CLI (gh) is missing. Install it from https://cli.github.com/ and run: gh auth login" >&2
  exit 1
fi
if ! "$GH" auth status >/dev/null 2>&1; then
  echo "==> Signing in to GitHub (the browser opens; authorize the code shown)"
  "$GH" auth login --hostname github.com --git-protocol https --web
fi
if ! git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  echo "This folder is not a git repository." >&2
  exit 1
fi
if [ -n "$(git status --porcelain)" ]; then
  echo "There are uncommitted changes. Commit before publishing." >&2
  exit 1
fi
if [ ! -f "$SETUP" ] || [ ! -f "$ZIP" ]; then
  echo "==> Release files are missing; running scripts/package.sh"
  bash scripts/package.sh
fi

if ! git remote get-url origin >/dev/null 2>&1; then
  echo "==> Creating public GitHub repository $REPO_NAME"
  "$GH" repo create "$REPO_NAME" --public --source=. --remote=origin \
    --description "Núcleo: a lightweight Windows web browser written in Rust, with a built-in AI Assistant with streaming, a dark Chrome-style interface, a native ad blocker (including YouTube) you can switch off, data sync from Chrome/Edge/Brave/Firefox (history, cookies, passwords and personal data), Google account linking, extensions installed directly from Chrome Web Store and Edge Add-ons, forced light/dark page themes, a customizable start page background with widgets, hardware acceleration control and Tor (DuckDuckGo) and Chrononium (Google) search engines" \
    --push
else
  echo "==> Pushing main to origin"
  git push -u origin main
fi

echo "==> Pushing tag $TAG"
git push origin "$TAG"

if "$GH" release view "$TAG" >/dev/null 2>&1; then
  echo "==> Release $TAG already exists; updating files"
  "$GH" release edit "$TAG" --title "Núcleo $VERSION" --notes-file "$NOTES"
  "$GH" release upload "$TAG" "$SETUP" "$ZIP" --clobber
else
  echo "==> Creating release $TAG"
  "$GH" release create "$TAG" "$SETUP" "$ZIP" \
    --title "Núcleo $VERSION" \
    --notes-file "$NOTES"
fi

URL=$("$GH" release view "$TAG" --json url -q .url)
echo "Done: $URL"
