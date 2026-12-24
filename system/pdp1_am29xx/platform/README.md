# pdp1_am29xx platform

Shared by every software title on this machine.

- [memory_map.md](memory_map.md) — address map and the ROM/RAM budget every title is measured against
- [io_map.md](io_map.md) — peripherals as the software sees them
- [link.ld](link.ld) — linker script for target images
- `runtime/` — reset/crt0 code and the target implementation of each title's HAL trait

Status: `memory_map.md`, `io_map.md` and `scripts/run_image.sh emulator`
are filled in. `link.ld`, `target.env` and `runtime/` stay template
placeholders until a PDP-1 code generator exists (ai_engineer#185).
