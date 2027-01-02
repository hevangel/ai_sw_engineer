# CP/M runtime

`crt0.s`: `_entry` at 0x0100 clears BSS, calls `_rust_main`, exits via
BDOS function 0. Exports `_bdos(func, arg) -> u16` (sdcccall(1):
HL=func, DE=arg; stub moves L to C and calls 0x0005). Stack is the
CCP-provided stack; no switch. Assemble with
`clang --target=z80-unknown-none-elf -c crt0.s` (llvm-z80 release).
