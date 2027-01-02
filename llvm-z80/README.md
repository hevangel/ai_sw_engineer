# llvm-z80

| | |
|---|---|
| Chip | Zilog Z80 (1976) — CPU of CP/M machines, ZX Spectrum, MSX, TRS-80, Osborne 1; SM83 variant in Game Boy |
| Word / address width | 8-bit word, 16-bit address space (64 KiB) |
| Strategy | Reuse pinned upstream `external/llvm-z80` (GlobalISel, SDCC ABI) like `llvm-mos6502` reuses llvm-mos; project-owned Rust route, linker scripts and qualification. No home-grown Z80 backend. |
| Rust target | `rust/z80-none.json` for a rustc linked against llvm-z80; stock nightly reaches the backend via the avr-none IR retarget route (below) |
| Status | **Spike-qualified (2026-12-28).** A `no_std` Rust program compiled avr-none IR → retarget → llvm-z80 23.1.7-r1 `llc`/`ld.lld` to a 919 B CP/M `.COM` ran correctly on `external/iz-cpm`. See [report/qualification.md](report/qualification.md). |

## Strategy

Per spec/llvm-backends.md ("prefer existing backends"), Z80 uses the
maintained upstream llvm-z80 backend pinned in `external/llvm-z80` at
release `llvmz80-23.1.7-r1`. Pin releases, not main: the backend is young
and -O1+ miscompiles are still being filed upstream, so every title is
oracle-tested (external/iz80 + external/iz-cpm for CP/M).

CPUs covered: `z80`, `z80-undoc`, `sm83`/`gbz80`. Not covered: Z180,
eZ80, Z80N, R800 (SDCC/z88dk territory), I/O-port address space
(`__sfr`-style `IN`/`OUT` from C/Rust — use asm stubs).

Rust route: stock rustc cannot take a z80 target JSON (its LLVM has no
Z80). Compile for `avr-none` with `-Zbuild-std=core` (fat LTO, opt-z),
retarget the IR header with `rust/retarget_ir.py`, then llvm-z80 `llc`.
Same route as `llvm-i8008`. The rust-z80 fork is not adopted: it lags
llvm-z80 by ~6 weeks and currently passes a removed target feature.

## Layout

| Path | Contents |
|---|---|
| [spec/isa.md](spec/isa.md) | Instruction set summary and sources |
| [spec/abi.md](spec/abi.md) | Data layout, registers, SDCC calling convention |
| [spec/codegen.md](spec/codegen.md) | How Rust reaches the backend; design as built |
| [spec/audit_upstream.md](spec/audit_upstream.md) | Upstream survey, pin, license, risks |
| [spec/asm_syntax.md](spec/asm_syntax.md) | Assembler syntax (LLVM MC integrated) |
| [plans/](plans/implementation_plan.md) | Implementation plan, [test plan](plans/testplan.md) |
| `rust/z80-none.json` | Rust target spec (must match spec/abi.md) |
| `rust/retarget_ir.py` | avr-none IR → z80 IR retarget, with refusals |
| `rust/smoke/` | Representative `no_std` smoke program (CP/M `.COM`) |
| [scripts/build.sh](scripts/build.sh) | Build smoke `.COM` (fetches pinned llvm-z80 release if `LLVM_Z80` unset) |
| [scripts/run_tests.sh](scripts/run_tests.sh) | Build + run smoke on external/iz-cpm, diff vs expected |
| [report/qualification.md](report/qualification.md) | Dated qualification record |

Consumer system: [system/cpm](../system/cpm/README.md).
