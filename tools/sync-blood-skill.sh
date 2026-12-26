#!/usr/bin/env bash
# Sync .agents/skills/blood to the Blood toolchain version pinned in workspace.blood.
# Safe to run from git hooks (post-checkout/post-merge) and T3 worktree creation scripts.
set -euo pipefail

strict=0
if [ "${1:-}" = "--strict" ]; then
  strict=1
fi

if ! root="$(git rev-parse --show-toplevel 2>/dev/null)"; then
  root="$(cd "$(dirname "$0")/.." && pwd)"
fi
ws="$root/workspace.blood"
if [ ! -f "$ws" ]; then
  ws="$root/blood/workspace.blood"
fi
link="$root/.agents/skills/blood"

if [ ! -f "$ws" ]; then
  if [ -L "$link" ]; then
    rm -f "$link"
  fi
  exit 0
fi

ver="$(sed -n 's/^[[:space:]]*toolchain:[[:space:]]*"\([^"]*\)".*/\1/p' "$ws" | head -n 1)"
if [ -z "$ver" ]; then
  echo "sync-blood-skill: no toolchain version found in $ws" >&2
  [ "$strict" -eq 1 ] && exit 1
  exit 0
fi

blood_home="${BLOOD_HOME:-$HOME/.blood}"
target="$blood_home/toolchains/v$ver/share/skill"

if [ ! -f "$target/SKILL.md" ]; then
  if command -v blood >/dev/null 2>&1; then
    echo "sync-blood-skill: installing blood toolchain $ver..." >&2
    if ! blood toolchain install "$ver" >&2; then
      echo "sync-blood-skill: failed to install blood toolchain $ver" >&2
      [ "$strict" -eq 1 ] && exit 1
      exit 0
    fi
  fi
fi

if [ ! -f "$target/SKILL.md" ]; then
  echo "sync-blood-skill: skill not found at $target (install blood $ver first)" >&2
  [ "$strict" -eq 1 ] && exit 1
  exit 0
fi

if [ -L "$link" ] && [ "$(readlink "$link")" = "$target" ]; then
  exit 0
fi

mkdir -p "$(dirname "$link")"
if [ -d "$link" ] && [ ! -L "$link" ]; then
  rm -rf "$link"
fi
ln -sfn "$target" "$link"
echo "sync-blood-skill: linked .agents/skills/blood -> $target"
