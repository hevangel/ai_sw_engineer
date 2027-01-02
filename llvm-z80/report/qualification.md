# llvm-z80 qualification

## 2026-12-28 spike (pre-scaffold, eval clones)

- Toolchain: llvm-z80 release 23.1.7-r1 (prebuilt Linux X64), nightly
  rustc avr-none IR retarget route, iz-cpm at 5f6ee4d / iz80 211644b.
- Program: no_std Rust, BDOS print, sum i^2 1..100, fib(20), i32
  div/mod. Result: 919 B `.COM`, output correct on iz-cpm
  (338350 / 6765 / 142857 rem 1). C equivalent via clang-z80: 773 B,
  identical output; Rust delta is runtime multiply helpers.
- iz80 conformance at pin: zexall + ex8080 pass, z80test 15
  undocumented subtests fail (see spec/isa.md).
- Not run: llvm-z80 lit suite; SDCC size comparison (SDCC not installed).

## Scaffold verification

`scripts/run_tests.sh` reproduces the spike from in-repo sources
(smoke crate + system/cpm platform). Record each rerun's date, size
and result here.

- 2027-01-01 scaffold rerun: `scripts/run_tests.sh` from in-repo
  sources (smoke crate + system/cpm platform crt0/link.ld) reproduced
  919 B SMOKE.COM, PASS on iz-cpm. Toolchain via `LLVM_Z80` env pointing
  at the pinned 23.1.7-r1 release; download path in build.sh untested.
