#!/usr/bin/env bash
# Run a CP/M .COM image. Usage: run_image.sh <secondary|emulator> <image.COM> [stdin-file]
# secondary -> external/iz-cpm (builds it if needed); emulator -> not yet implemented.
set -euo pipefail
sim="${1:?sim}"; image="${2:?image}"; input="${3:-/dev/null}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
case "$sim" in
  secondary)
    izcpm="$root/external/iz-cpm/target/release/iz-cpm"
    if [[ ! -x "$izcpm" ]]; then
      ( cd "$root/external/iz-cpm" && cargo build --release -q )
    fi
    timeout 30 "$izcpm" "$image" < "$input"
    ;;
  *)
    echo "ERROR: run_image.sh sim '$sim' not implemented (secondary only)" >&2
    exit 2
    ;;
esac
