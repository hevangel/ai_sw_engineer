# CP/M Rust system emulator — spec

Host library and `cpm-emulator` executable that run original and
compiled `.COM` images through the CP/M 2.2 machine contract. Separate
from title reimplementations and the llvm-z80 backend.

Status: scaffolded, placeholder core (template echo behavior). Until
the real core lands, `external/iz-cpm` is the execution oracle.

## Sources

- CP/M 2.2 Interface Guide; platform/memory_map.md, platform/io_map.md
- external/iz80 + external/iz-cpm (BSD-3, pins in external/README.md)

## Chip cores and dependencies

| Component | Source | Shared with another adapter? |
|---|---|---|
| CPU (Z80) | planned: external/iz80 `211644b` (BSD-3) | **Yes — same core as iz-cpm oracle.** This emulator will not be an independent oracle vs iz-cpm; independence comes from zexall/ex8080 conformance and a second CP/M emulator for sign-off. |
| BDOS/BIOS | planned: own implementation from Interface Guide | No (iz-cpm's BDOS is the reference behavior to match) |

## Machine contract

- 64 KiB RAM, page-zero layout per platform/memory_map.md; `.COM`
  image loaded at 0x0100, SP at TPA top, PC=0x0100.
- BDOS functions per platform/io_map.md; console + FCB file I/O on a
  host directory mapped as drive A:.
- Reset: reload image, clear RAM above TPA, restore page zero.
- Timing: per-instruction, not cycle-exact (iz80 cycle counts are
  approximate); no timing-sensitive title sign-off on this emulator.

## Input and output contract

- Input: stdin bytes for console reads; transcript replay format as
  template (`> hex` in, `< hex` out).
- Output: console bytes; exit nonzero on invalid image (> TPA size,
  empty).

## Unsupported hardware and variants

CP/M 3 / MP/M, banked memory, machine-specific BIOS/ports, undocumented
Z80 behaviour (iz80 z80test gaps), cycle-exact timing.

## Assumption ledger

| ID | Assumption | Why the docs don't settle it | How it is validated |
|---|---|---|---|
| C1 | iz-cpm BDOS semantics = CP/M 2.2 for used functions | emulator, not original | per-title transcript + second emulator before sign-off |
