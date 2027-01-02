# CP/M 2.2

CPU: Zilog Z80 (also 8080). Backend: `llvm-z80`.

## History

CP/M (Control Program for Microcomputers), written by Gary Kildall at
Digital Research; CP/M 1.0 in 1974, CP/M 2.2 in 1979 became the
standard OS for 8080/Z80 machines (Osborne 1, Kaypro, TRS-80 Model 4,
countless S-100 systems) and the model for MS-DOS's API. Programs are
`.COM` images loaded at 0x0100 in the Transient Program Area, calling
the BDOS through 0x0005. This folder targets CP/M 2.2 on Z80; the
machine is the OS contract, not one vendor's hardware.

## Machine summary

- CPU: Z80 (documented ISA; see llvm-z80/spec/isa.md oracle limits)
- RAM: 64 KiB flat; TPA from 0x0100 to CCP/BDOS/BIOS (machine-dependent,
  typically 0xDC00+ for a 64K system)
- I/O: BDOS calls via `CALL 0x0005`, function in C, arg in DE
  ([platform/io_map.md](platform/io_map.md))
- Memory map: [platform/memory_map.md](platform/memory_map.md)

## Simulators

- Secondary/oracle (external/): `external/iz-cpm` on `external/iz80`
  (BSD-3) — runs `.COM` images directly; spike-verified 2026-12-28
- Local Rust system emulator: [emulator/](emulator/README.md) —
  scaffolded, placeholder core; planned wrapper over the iz80 core
  with the CP/M machine contract in emulator/spec/spec.md. Until it
  exists, iz-cpm is the execution oracle (shared-core caveat recorded
  there).
- Primary (ai_hw_engineer): no CP/M machine; Z80 CPU core status to
  confirm there before any hardware-oracle claim.

## Software

| Title | Year | Original authors | Status | Folder |
|---|---|---|---|---|
| — | | | no title yet; smoke program in llvm-z80/rust/smoke | |

## Sources

- Digital Research, CP/M 2.2 Interface Guide / Operating System Manual
- seasip.info CP/M BDOS reference (function list)
- Zilog Z80 CPU User Manual UM0080
