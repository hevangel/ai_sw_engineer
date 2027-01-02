# Upstream audit: llvm-z80 (2026-12-28)

- Upstream: github.com/llvm-z80/llvm-z80, Apache-2.0 WITH LLVM-exception
  (verified in LICENSE.TXT). Pinned `external/llvm-z80` at release
  `llvmz80-23.1.7-r1` (`5ac7551`, 2026-12-20). Releases every 2–3 weeks
  with Linux/macOS/Windows assets; prebuilt release is z80/sm83-only
  (220 MB Linux X64) — prefer it over a source build.
- Size/maturity: 111 files, ~23k lines C++ + 3k TableGen in
  `llvm/lib/Target/Z80`; 194 CodeGen lit test files; CI on PRs.
- Bus factor ~2 (zlfn, ravn). AI contributions explicitly permitted
  upstream with human review — verify by tests, as our own agents' output.
- Risks: -O1+ miscompiles still filed (Dec 2026: PEI assertion, spill
  clobber, CodeGenPrepare miscompile). Mitigation: release pins,
  oracle per title, upstream bug reports. License allows forking/
  patching in-tree if upstream stalls.
- Alternatives considered: SDCC (mature, variant coverage, z88dk libs —
  kept as ABI/codegen oracle, not toolchain); clang-retro Z80 backend
  (SelectionDAG, 7 test files — not competitive; its value is i8086);
  jacobly0/CEdev eZ80 fork (mature for eZ80 ADL, no Rust/SDCC ABI);
  rust-z80 fork (lags llvm-z80, version skew — revisit if it catches up
  and `z80-interrupt` ABI is needed); writing our own backend (rejected:
  spec says prefer existing).
- Codegen vs SDCC: mixed. Smaller than SDCC on real firmware in one
  measurement; 1.35–1.44x slower on some benchmarks. Measure per title.
