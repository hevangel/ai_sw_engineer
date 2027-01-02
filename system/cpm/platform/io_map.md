# CP/M 2.2 I/O map (BDOS)

Entry: `CALL 0x0005`, function number in C, argument in DE (E for
byte args), return in A (byte) / HL (word). From Rust/C via the
`bdos(func, arg)` stub in platform/runtime/crt0.s (sdcccall(1):
HL=func, DE=arg).

| Function | Name | Behavior |
|---|---|---|
| 0 | P_TERMCPM | warm boot / exit to CCP |
| 1 | C_READ | console input, echo |
| 2 | C_WRITE | console output (E=char) |
| 6 | C_RAWIO | direct console I/O |
| 9 | C_WRITESTR | print `$`-terminated string at DE |
| 10 | C_READSTR | read console line into buffer at DE |
| 11 | C_STAT | console status |
| 12 | S_BDOSVER | version (HL=0x0022 for CP/M 2.2) |
| 13-17 | disk reset/select/open/close/search | FCB at DE |
| 20-22 | sequential read/write, make file | FCB at DE, DMA buffer |
| 26 | F_DMAOFF | set DMA address (DE) |
| 33-36 | random read/write, file size | FCB at DE |

Full list: CP/M 2.2 Interface Guide; seasip.info BDOS reference.
Direct hardware I/O ports are machine-specific and out of scope for
portable titles; BIOS jump table (via warm-boot vector) likewise.

ASSUMPTION (spec C1): iz-cpm's BDOS semantics match CP/M 2.2 for the
functions a title uses; validated per title by oracle transcript, and
against a second CP/M emulator (RunCPM/z80pack) before sign-off.
