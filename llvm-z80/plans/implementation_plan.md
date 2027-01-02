# llvm-z80 implementation plan

Adopt, don't build. Done: upstream audit, external pin (PR #368),
CP/M spike qualification, this scaffold (spec, retarget script, smoke).

Next, in order:
1. Docker/toolchain: fetch pinned llvm-z80 release in the image build
   (version + hash), as rust-mos comes from a pinned upstream image.
2. First real title on system/cpm; size vs SDCC-compiled equivalent.
3. Track upstream releases; bump pin per release after smoke + title
   oracle suites pass. Report miscompiles upstream with reduced cases.
4. Revisit rust-z80 only if it catches up to the pinned LLVM and a
   title needs `z80-interrupt` ABI or inline asm with Z80 registers.
