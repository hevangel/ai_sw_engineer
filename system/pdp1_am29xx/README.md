# pdp1_am29xx — DEC PDP-1

CPU: the PDP-1 instruction set (18-bit words, one's complement), as built
from Am2901/Am2910 bit slices in ai_hw_engineer
`system/pdp1_am29xx`. Backend: `llvm-pdp1`, planned and gated on the
exact-ISA toolchain issue
([ai_engineer#185](https://github.com/hevangel/ai_engineer/issues/185)).
Tracking issue: [ai_engineer#186](https://github.com/hevangel/ai_engineer/issues/186).

## History

DEC launched the PDP-1, its first computer, in 1959; about 50 were built,
and Spacewar! was written on one
([Computer History Museum PDP-1 restoration](https://www.computerhistory.org/pdp-1/)).
The first deliveries are usually dated to December 1959, but the CHM page
gives no month, so none is claimed here.

## Machine summary

- CPU: 18-bit words, one's complement with end-around carry, 5 µs core
  cycle; 28 instruction codes of the September 1961 instruction list
  (F-16), including the multiply and divide *steps*.
- Memory: 4096 words of core; 4K–64K behind the Type 15 extension.
- I/O: paper-tape reader and punch, typewriter, Type 30 point-plot display,
  Spacewar! control boxes, sequence break; see
  [platform/io_map.md](platform/io_map.md) and
  [platform/memory_map.md](platform/memory_map.md).

## Simulators

- Local Rust system emulator: [emulator/](emulator/README.md). Its own
  processor and device models, written from the 1961 handbook; it shares
  no code with either oracle below. It includes the paper-tape and FIO-DEC
  host tools (`pdp1-tape`).
- Primary (ai_hw_engineer): `$AI_HW_ENGINEER/system/pdp1_am29xx`, the
  Am29xx RTL (Verilator model `Vpdp1_am29xx`).
  [emulator/scripts/compare_rtl.sh](emulator/scripts/compare_rtl.sh) checks
  the emulator against it instruction by instruction.
- Secondary: SIMH `pdp1` (not a submodule here). ai_hw_engineer's tests
  compare the RTL with it, and its Spacewar! point stream is a prefix of the
  RTL's, which the emulator matches.

## Software catalog

Inventory for ai_engineer#186. A title is listed with its source only
where the source has been seen; "candidate" rows still need their exact
revision and provenance before any work starts. No unlicensed paper tape is
committed: tapes are referenced by SHA-256.

| Title | Year | Original authors | Source and revision | Status here | Folder |
|---|---|---|---|---|---|
| Spacewar! 3.1 | 1962 | Steve Russell, with Martin Graetz, Wayne Wiitanen, Dan Edwards, Peter Samson, Alan Kotok | RIM tape, SHA-256 `de2fe6680b40bb67b0c3408b734e5d2cdb13a41683fd851aa9d1bbd758261a14` (8,570 frames), as committed in ai_hw_engineer `system/pdp1_am29xx/tests/data/spacewar.rim`; where that copy came from is not recorded there (gap) | runs on the emulator: core image, 427,328 instructions and 72,818 display points identical to the RTL | not yet a title folder |
| Spacewar! 4.1 (CHM 2005 modification of "spacewar 4.1 2/20/63 dfw") | 1963 / 2005 | as above; the 4.1 header's initials "dfw" are not resolved here | `sw41f.mac` / `sw41f.rim`, bitsavers `bits/DEC/pdp1/from_peter_samson/` (cited by ai_hw_engineer's spec; not fetched here: bitsavers refused this sandbox) | candidate | — |
| RIM loader | 1961 | DEC | the first section of each RIM tape | the emulator's READ IN and `pdp1-tape rim2hex`/`split` decode it | — |
| DEC MACRO assembler, DDT, Expensive Desk Calculator, Expensive Typewriter | early 1960s | various (to be sourced) | not yet located | candidates from the issue; inventory pending | — |

Original programs run as regression evidence for the hardware are kept
apart from any Rust rewrite. A rewrite of a title (`./scripts/new_software.sh
pdp1_am29xx <title>`) waits on the catalog review the issue asks for, and a
native PDP-1 build of Rust waits on ai_engineer#185.

## Sources

- DEC, *F-15B PDP-1 Handbook* (1961):
  <https://bitsavers.trailing-edge.com/pdf/dec/pdp1/F15B_PDP1_Handbook_1961.pdf>
- DEC, *F-16 PDP-1 Instruction List* (September 1961):
  <https://bitsavers.org/pdf/dec/pdp1/F-16_PDP-1_Instruction_List_196109.pdf>
- ai_hw_engineer `system/pdp1_am29xx/spec/spec.md`: the machine profile
  both repositories build to.
- SIMH `PDP1/pdp1_cpu.c`, `pdp1_stddev.c`, `pdp1_dpy.c` (commit
  698dc8a1): FIO-DEC tables and the details the handbook leaves open.
