# Z80 assembler syntax

LLVM MC integrated assembler, Zilog syntax: `ld hl, 0x1234`, `call 0x0005`,
`jr z, label`, numeric local labels (`1:` / `jr z, 1f`). Directives:
`.section .text.entry,"ax",@progbits`, `.globl`, `.byte/.word`.
Assemble with `clang --target=z80-unknown-none-elf -c stub.s`.
Symbols gain a leading `_` in objects; asm stubs reference `_rust_main`
and export `_bdos` to match Rust/C declarations.
