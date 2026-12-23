#!/usr/bin/env bash
set -euo pipefail

# Reproducible native Linux build script for VedioNotes (Rust + Rune).
# Usage:
#   ./scripts/build-linux.sh                  # Release, no tooling (formal binary)
#   ./scripts/build-linux.sh --tooling        # Release, with headless tooling (--snap/--tree/--script)
#   ./scripts/build-linux.sh --debug          # Debug build with tooling

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

PROFILE_ARGS=(--release)
FEATURE_ARGS=(--no-default-features)
EXTRA_ARGS=()

for arg in "$@"; do
  case "$arg" in
    --tooling)
      FEATURE_ARGS=(--features tooling)
      ;;
    --debug)
      PROFILE_ARGS=()
      FEATURE_ARGS=(--features tooling)
      ;;
    *)
      EXTRA_ARGS+=("$arg")
      ;;
  esac
done

exec cargo build \
  --manifest-path "$REPO_DIR/Cargo.toml" \
  -p vedionotes-desktop \
  "${PROFILE_ARGS[@]}" \
  "${FEATURE_ARGS[@]}" \
  "${EXTRA_ARGS[@]}"
