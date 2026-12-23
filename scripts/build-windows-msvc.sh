#!/usr/bin/env bash
set -euo pipefail

# Reproducible Windows x86_64-pc-windows-msvc cross-compile script (clang-cl + lld-link + xwin).
# Prerequisites:
#   - clang-cl, lld-link, llvm-lib, llvm-rc in PATH (or /usr/local/bin)
#   - xwin MSVC/Windows SDK sysroot at $XWIN_DIR (default: $HOME/.xwin-sdk)
#   - rustup target add x86_64-pc-windows-msvc
# Usage:
#   ./scripts/build-windows-msvc.sh              # Release, no tooling (formal exe)
#   ./scripts/build-windows-msvc.sh --tooling    # Release, with headless tooling

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
XWIN_DIR="${XWIN_DIR:-$HOME/.xwin-sdk}"

if [[ ! -d "$XWIN_DIR/crt" || ! -d "$XWIN_DIR/sdk" ]]; then
  echo "ERROR: xwin sysroot not found at $XWIN_DIR" >&2
  echo "Install it via: xwin --accept-license splat --output \"$XWIN_DIR\"" >&2
  exit 1
fi

export PATH="/usr/local/bin:$PATH"
for tool in clang-cl lld-link llvm-lib llvm-rc; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "ERROR: required tool '$tool' not found in PATH" >&2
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

export CC_x86_64_pc_windows_msvc="clang-cl"
export CXX_x86_64_pc_windows_msvc="clang-cl"
export AR_x86_64_pc_windows_msvc="llvm-lib"
export RC_x86_64_pc_windows_msvc="llvm-rc"

CL_FLAGS="--target=x86_64-pc-windows-msvc /imsvc${XWIN_DIR}/crt/include /imsvc${XWIN_DIR}/sdk/include/ucrt /imsvc${XWIN_DIR}/sdk/include/um /imsvc${XWIN_DIR}/sdk/include/shared /imsvc${XWIN_DIR}/sdk/include/winrt /imsvc${XWIN_DIR}/sdk/include/cppwinrt -Wno-unused-command-line-argument"
export CFLAGS_x86_64_pc_windows_msvc="$CL_FLAGS"
export CXXFLAGS_x86_64_pc_windows_msvc="$CL_FLAGS"
export INCLUDE="${XWIN_DIR}/crt/include;${XWIN_DIR}/sdk/include/ucrt;${XWIN_DIR}/sdk/include/um;${XWIN_DIR}/sdk/include/shared;${XWIN_DIR}/sdk/include/winrt;${XWIN_DIR}/sdk/include/cppwinrt"
export LIB="${XWIN_DIR}/crt/lib/x86_64;${XWIN_DIR}/sdk/lib/um/x86_64;${XWIN_DIR}/sdk/lib/ucrt/x86_64"

export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER="lld-link"
export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="-Lnative=${XWIN_DIR}/crt/lib/x86_64 -Lnative=${XWIN_DIR}/sdk/lib/um/x86_64 -Lnative=${XWIN_DIR}/sdk/lib/ucrt/x86_64"

exec cargo build \
  --manifest-path "$REPO_DIR/Cargo.toml" \
  -p vedionotes-desktop \
  --target x86_64-pc-windows-msvc \
  "${PROFILE_ARGS[@]}" \
  "${FEATURE_ARGS[@]}" \
  "${EXTRA_ARGS[@]}"
