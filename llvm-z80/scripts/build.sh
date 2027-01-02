#!/usr/bin/env bash
# Build the Z80 smoke program to a CP/M .COM.
# Rust avr-none IR -> retarget -> llvm-z80 llc -> ld.lld (system/cpm platform).
# Env: LLVM_Z80 = path to an llvm-z80 release tree (bin/ + lib/z80/).
#      Unset: download the pinned release into llvm-z80/build/toolchain/.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
backend="$(cd "$here/.." && pwd)"
root="$(cd "$backend/.." && pwd)"
out="$backend/build"
mkdir -p "$out"
export PATH="$HOME/.cargo/bin:$PATH"

PIN="23.1.7-r1"
if [[ -z "${LLVM_Z80:-}" ]]; then
  LLVM_Z80="$out/toolchain/LLVM-Z80-$PIN-Linux-X64"
  if [[ ! -x "$LLVM_Z80/bin/llc" ]]; then
    echo "==> fetching llvm-z80 $PIN release"
    mkdir -p "$out/toolchain"
    curl -fsSL "https://github.com/llvm-z80/llvm-z80/releases/download/llvmz80-$PIN/LLVM-Z80-$PIN-Linux-X64.tar.xz" \
      | tar -xJ -C "$out/toolchain"
  fi
fi
echo "==> llvm-z80: $LLVM_Z80"
"$LLVM_Z80/bin/llc" --version | head -2

echo "==> rustc avr-none IR (smoke)"
export CARGO_TARGET_DIR="$out/cargo"
export RUSTFLAGS="-C target-cpu=atmega328p -C opt-level=z -C panic=abort -C lto=fat -C embed-bitcode=yes -C linker=/bin/true"
( cd "$backend/rust/smoke" && cargo +nightly rustc --release --bin z80-smoke \
    --target avr-none -Z build-std=core \
    -Z build-std-features=compiler-builtins-mem \
    -- --emit=llvm-ir -o "$out/smoke_avr.ll" )

echo "==> retarget IR to z80"
python3 "$backend/rust/retarget_ir.py" "$out/smoke_avr.ll" "$out/smoke_z80.ll"

echo "==> llc + stub + link (org 0x100, system/cpm platform)"
"$LLVM_Z80/bin/llc" -mtriple=z80-unknown-none-elf -O2 -function-sections \
  -filetype=obj "$out/smoke_z80.ll" -o "$out/smoke.o" 2>/dev/null
"$LLVM_Z80/bin/clang" --target=z80-unknown-none-elf \
  -c "$root/system/cpm/platform/runtime/crt0.s" -o "$out/crt0.o"
"$LLVM_Z80/bin/ld.lld" -T "$root/system/cpm/platform/link.ld" \
  "$out/crt0.o" "$out/smoke.o" "$LLVM_Z80/lib/z80/z80_rt.a" -o "$out/smoke.elf"
"$LLVM_Z80/bin/llvm-objcopy" -O binary "$out/smoke.elf" "$out/SMOKE.COM"
echo "==> $out/SMOKE.COM ($(stat -c%s "$out/SMOKE.COM") bytes)"
