# Z80 ISA summary

Zilog Z80 (1976), Federico Faggin/Masatoshi Shima. 8-bit accumulator
architecture, 16-bit address bus, 64 KiB flat space, separate I/O space
(256 ports, `IN`/`OUT`). Register set: AF BC DE HL, shadow AF' BC' DE'
HL', IX/IY index registers, SP, PC, I/R. Instruction prefixes CB (bit/
rotate), ED (block transfer, IM, `LD A,I/R`), DD/FD (IX/IY).

Authoritative sources: Zilog Z80 CPU User Manual (UM0080) and the
undocumented-opcode literature (Sean Young, "The Undocumented Z80
Documented"). Expected behaviour for titles comes from those documents
and the original binary, never from our emulator.

Oracle status (external/iz80, verified 2026-12-28): documented ISA
passes zexall + ex8080; undocumented behaviour fails 15 z80test
subtests (SCF/CCF flag bits, SRO, BIT/SET/RES (XY), IN family,
LD A,I/R). Titles depending on undocumented behaviour need a second
oracle (MAME-class) until iz80 improves.
