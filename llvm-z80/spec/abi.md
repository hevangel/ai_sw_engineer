# Z80 ABI (llvm-z80, pinned 23.1.7-r1)

Recorded before code; `rust/z80-none.json` must match exactly.

## Data layout

- LLVM data layout: `e-m:o-p:16:8-i16:8-i32:8-i64:8-i128:8-f16:8-f32:8-f64:8-f128:8-ve-a:8-n8:16`
- Triple: `z80-unknown-none-elf` (SM83: `sm83-nintendo-none-elf`)
- Little-endian, 16-bit pointers, single address space, static relocation
- Native widths n8/n16; i32/i64/i128 and f32 are runtime-library calls
- C `int` is 16-bit; symbols are `_`-prefixed in objects (`_main`, `_bdos`)

## Registers

| Class | Registers | Allocatable | Notes |
|---|---|---|---|
| GR8 | B C D E H L A | yes | A is the accumulator singleton class, global priority |
| GR16 | BC DE HL | yes | |
| Any16 | BC DE HL IX IY | spills | IX is callee-saved |
| Shadow | AF' BC' DE' HL' | **no** | not allocatable — real limitation vs hand-written Z80 |

## Calling convention

Default `__sdcccall(1)` (SDCC-compatible): i8 args in A, L; i16 in HL, DE;
i32 in HL:DE; further args on stack. Returns: i8 in A, i16 in HL,
i32 in HL:DE. Callee-saved: IX only. Also available: `__sdcccall(0)`
(all-stack), sccz80 `__smallc`, z88dk `__z88dk_fastcall`, interrupt CC
(saves AF, BC, DE, HL, IX, IY).

Stack grows down; CP/M provides SP at the top of the TPA. Static frame
allocation exists for non-reentrant functions.

## Relocations and object format

ELF32, `EM_Z80`, integrated MC assembler/disassembler, `ld.lld` linker.
Alternate SDCC path (`z80-unknown-none-sdcc` → sdasz80/sdldz80) exists
upstream; we use the ELF path.

## Runtime library

`z80_rt.a` (in the release, `lib/z80/`; no `lib` prefix — pass the
archive path to `ld.lld`, `-lz80_rt` does not resolve). Exports i16/i32/
i64/i128 div/mod, IEEE f32 add/sub/mul/div/cmp, f16 conversion, mem*
helpers. i128/f16 are experimental upstream.
