#!/usr/bin/env bash
set -euo pipefail

# Reproducible Windows x86_64-pc-windows-gnu cross-compile script (MinGW-w64).
# Prerequisites:
#   - mingw-w64 (x86_64-w64-mingw32-gcc, x86_64-w64-mingw32-g++, x86_64-w64-mingw32-windres)
#   - rustup target add x86_64-pc-windows-gnu
# Usage:
#   ./scripts/build-windows-gnu.sh              # Release, no tooling (formal exe)
#   ./scripts/build-windows-gnu.sh --tooling    # Release, with headless tooling

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

for tool in x86_64-w64-mingw32-gcc x86_64-w64-mingw32-g++ x86_64-w64-mingw32-windres; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "ERROR: required tool '$tool' not found in PATH" >&2
    echo "Install it via: sudo apt-get install -y mingw-w64" >&2
    exit 1
  fi
done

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

export CC_x86_64_pc_windows_gnu="x86_64-w64-mingw32-gcc"
export CXX_x86_64_pc_windows_gnu="x86_64-w64-mingw32-g++"
export AR_x86_64_pc_windows_gnu="x86_64-w64-mingw32-ar"
export WINDRES="x86_64-w64-mingw32-windres"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="x86_64-w64-mingw32-gcc"

exec cargo build \
  --manifest-path "$REPO_DIR/Cargo.toml" \
  -p vedionotes-desktop \
  --target x86_64-pc-windows-gnu \
  "${PROFILE_ARGS[@]}" \
  "${FEATURE_ARGS[@]}" \
  "${EXTRA_ARGS[@]}"
