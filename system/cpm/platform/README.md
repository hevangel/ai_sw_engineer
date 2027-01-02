# CP/M platform

Shared by every CP/M title: memory_map.md, io_map.md (BDOS contract),
link.ld (org 0x0100), runtime/crt0.s (entry + BDOS stub).
Build route: llvm-z80/scripts/build.sh is the worked example.
