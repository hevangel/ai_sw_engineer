#!/usr/bin/env bash
# Build smoke .COM and run it on external/iz-cpm; diff vs expected output.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
backend="$(cd "$here/.." && pwd)"
root="$(cd "$backend/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"

"$here/build.sh"

izcpm="$root/external/iz-cpm/target/release/iz-cpm"
if [[ ! -x "$izcpm" ]]; then
  echo "==> building external/iz-cpm"
  ( cd "$root/external/iz-cpm" && cargo build --release -q )
fi

echo "==> run on iz-cpm"
actual="$(timeout 10 "$izcpm" "$backend/build/SMOKE.COM" < /dev/null | tr -d '\r')"
expected="Rust on Z80 via llvm-z80
sum i^2 1..100 = 338350
fib(20) = 6765
1000000/7 = 142857 rem 1"
echo "$actual"
if [[ "$actual" == "$expected" ]]; then
  echo "PASS: smoke output matches expected"
else
  echo "FAIL: expected:" >&2; echo "$expected" >&2; exit 1
fi
